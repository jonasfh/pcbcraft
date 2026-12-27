//! Stories for the Files workspace: the tool bar, the project summary, the Project files
//! table, Recent projects, the Properties aside and the pages behind Open, Import and Export.
//!
//! Context: the Workspace contract in `workspace.rs` and `files_home.rs`. Every story
//! points the recents file at a folder of its own, so none touches the real list.
use super::super::*;
use super::support::*;

/// Recents kept in a settings folder of their own for the length of a story.
struct IsolatedRecents {
    config: pcbcraft_engine::user_config::UserConfig,
    dir: tempfile::TempDir,
}

impl IsolatedRecents {
    fn new() -> Result<Self, String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let config = pcbcraft_engine::user_config::UserConfig::in_folder(dir.path().join("config"));
        pcbcraft_engine::recents::clear_recent_paths(&config);
        Ok(Self { config, dir })
    }

    fn file(&self, name: &str) -> String {
        self.dir.path().join(name).to_string_lossy().into_owned()
    }
}

/// The sample board saved as two projects, then a new app showing the Files tab.
fn files_tab(recents: &IsolatedRecents) -> Result<(egui::Context, App, [String; 2]), String> {
    let shared = session_with(&recents.config);
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    let files = [
        recents.file("alpha.pcbcraft"),
        recents.file("beta.pcbcraft"),
    ];
    for file in &files {
        app.path = file.clone();
        if !app.tool_call("save", json!({"path": file})) {
            return Err(format!("could not save {file}: {}", app.message));
        }
    }
    app.change_tab(Tab::Files);
    let ctx = egui::Context::default();
    let _ = waits_until(&ctx, &mut app, |app| {
        app.files_home.settled(&app.files_listed())
    });
    Ok((ctx, app, files))
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Press an item in the open app-menu popup (File, Edit, …), not a tool bar control
/// that happens to use the same label.
fn tap_file_menu_item(ctx: &egui::Context, app: &mut App, label: &str) -> Result<(), String> {
    use egui::accesskit::Role;
    use std::collections::{HashMap, HashSet};

    ctx.enable_accesskit();
    frame(ctx, app, vec![], egui::Modifiers::NONE);
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .ok_or_else(|| "no accessibility tree while the menu is open".to_owned())?;
    let menu_ids: HashSet<u64> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Menu)
        .map(|(id, _)| id.0)
        .collect();
    if menu_ids.is_empty() {
        return Err("the menu popup is not open".to_owned());
    }
    let mut parent: HashMap<u64, u64> = HashMap::new();
    for (id, node) in &update.nodes {
        for child in node.children() {
            parent.insert(child.0, id.0);
        }
    }
    let in_menu = |node_id: u64| {
        let mut current = Some(node_id);
        while let Some(id) = current {
            if menu_ids.contains(&id) {
                return true;
            }
            current = parent.get(&id).copied();
        }
        false
    };
    for (id, node) in &update.nodes {
        if node.role() != Role::MenuItem || node.label() != Some(label) || !in_menu(id.0) {
            continue;
        }
        let Some(bounds) = node.bounds() else {
            continue;
        };
        let pos = egui::pos2(
            (bounds.x0 as f32 + bounds.x1 as f32) / 2.0,
            (bounds.y0 as f32 + bounds.y1 as f32) / 2.0,
        );
        return tap_at(ctx, app, pos);
    }
    Err(format!("{label} is not in the open menu popup"))
}

/// Row height on the Recent projects list (name plus when it was opened).
const RECENT_ROW_HEIGHT: f32 = crate::ui_kit::rows::FINDING_ROW_HEIGHT;

/// Click Open on the recent row whose name is `project_name`.
fn tap_recent_row_open(
    ctx: &egui::Context,
    app: &mut App,
    project_name: &str,
) -> Result<(), String> {
    let mut row_y = None;
    for _ in 0..3 {
        let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
        for shape in &output.shapes {
            if let egui::Shape::Text(t) = &shape.shape
                && t.galley.text() == project_name
            {
                let center = t.pos + t.galley.size() / 2.0;
                if shape.clip_rect.contains(center) && center.y >= TOOL_BAR_BOTTOM {
                    row_y = Some(center.y);
                    break;
                }
            }
        }
        if row_y.is_some() {
            break;
        }
    }
    let row_y = row_y.ok_or_else(|| format!("{project_name} is not in Recent projects"))?;
    for _ in 0..3 {
        let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
        let at = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(t) = &shape.shape
                    && t.galley.text() == t!("files.details.open")
                {
                    let center = t.pos + t.galley.size() / 2.0;
                    if shape.clip_rect.contains(center)
                        && center.y >= TOOL_BAR_BOTTOM
                        && (center.y - row_y).abs() <= RECENT_ROW_HEIGHT / 2.0
                    {
                        return Some(center);
                    }
                }
                None
            })
            .next_back();
        if let Some(pos) = at {
            return tap_at(ctx, app, pos);
        }
    }
    Err(format!("Open is not on the recent row for {project_name}"))
}

/// True when `value` is painted in the Files stat card whose caption is `caption`.
///
/// Card captions use the section caption style, which uppercases the label on screen.
/// Counts use the display role; the board shape card paints its detail in caption size.
fn card_shows_value(
    ctx: &egui::Context,
    app: &mut App,
    caption: &str,
    value: &str,
) -> Result<bool, String> {
    let painted_caption = caption.to_uppercase();
    let expect_display = !value.contains(',');
    let min_height = crate::fonts::SIZE_DISPLAY - 4.0;
    for _ in 0..6 {
        let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
        let captions: Vec<(egui::Pos2, egui::Vec2)> = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(t) = &shape.shape {
                    let words = t.galley.text();
                    (words == painted_caption || words == caption)
                        .then_some((t.pos, t.galley.size()))
                } else {
                    None
                }
            })
            .collect();
        for (cap_pos, cap_size) in captions {
            let col_min_x = cap_pos.x - 8.0;
            // Parts, nets and checks paint the count under the caption. The board shape card
            // lays the preview beside the name and detail line, so the detail sits farther right.
            let col_max_x = if value.contains(',') {
                cap_pos.x + 380.0
            } else {
                cap_pos.x + cap_size.x.max(72.0) + 96.0
            };
            let row_min_y = cap_pos.y + cap_size.y - 2.0;
            let row_max_y = cap_pos.y + 200.0;
            let found = output.shapes.iter().any(|shape| {
                if let egui::Shape::Text(t) = &shape.shape
                    && t.galley.text() == value
                {
                    if expect_display && t.galley.size().y < min_height {
                        return false;
                    }
                    let center = t.pos + t.galley.size() / 2.0;
                    return center.x >= col_min_x
                        && center.x <= col_max_x
                        && center.y >= row_min_y
                        && center.y <= row_max_y;
                }
                false
            });
            if found {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Press a gated control in the stat card whose caption is `caption`.
///
/// Several cards share the same link label (for example Open Findings on Checks
/// and on Next). This helper only hits a control in the column under `caption`.
fn tap_stat_card_control(
    ctx: &egui::Context,
    app: &mut App,
    caption: &str,
    control_id: &str,
) -> Result<(), String> {
    let painted_caption = caption.to_uppercase();
    for _ in 0..6 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
        let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
        let column = output.shapes.iter().find_map(|shape| {
            if let egui::Shape::Text(t) = &shape.shape {
                let words = t.galley.text();
                (words == painted_caption || words == caption).then(|| {
                    let cap_pos = t.pos;
                    let cap_size = t.galley.size();
                    (
                        cap_pos.x - 8.0,
                        cap_pos.x + cap_size.x.max(72.0) + 96.0,
                        cap_pos.y,
                    )
                })
            } else {
                None
            }
        });
        let Some((col_min_x, col_max_x, cap_y)) = column else {
            continue;
        };
        let row_max_y = cap_y + 280.0;
        if let Some(control) = super::audit::controls(ctx, app).into_iter().find(|c| {
            c.enabled && c.id.as_deref() == Some(control_id) && {
                let center = c.rect.center();
                center.x >= col_min_x
                    && center.x <= col_max_x
                    && center.y > cap_y
                    && center.y < row_max_y
            }
        }) {
            return tap_at(ctx, app, control.rect.center());
        }
    }
    Err(format!(
        "{control_id} is not in the {caption} stat card column"
    ))
}

#[test]
fn a_newcomer_opens_files_and_sees_the_project_summary() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    for words in [
        "PROJECT",
        "PARTS",
        "NETS",
        "BOARD SHAPE",
        "CHECKS",
        "Shape of each layer",
        "Next",
        "Recent projects",
        "alpha",
        "beta",
        "beta.pcbcraft",
        "DESIGN",
    ] {
        assert!(
            paints_text_tall(&ctx, &mut app, words)?,
            "the Files page shows {words}"
        );
    }
    assert_eq!(app.files_home.page, files_home::Page::Home);
    assert_eq!(app.path, files[1], "the last saved project is the open one");
    Ok(())
}

#[test]
fn a_newcomer_finds_the_tool_bar_and_the_project_files_on_the_files_tab() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    for command in [
        "New",
        "Open",
        "Save",
        "Import",
        "Export",
        "Open sample project",
    ] {
        assert!(
            paints_text(&ctx, &mut app, command)?,
            "the tool bar has {command}"
        );
    }
    let aside_tabs = |app: &App| -> Vec<&'static str> {
        app.workspace().left_tabs().iter().map(|t| t.id).collect()
    };
    assert_eq!(
        aside_tabs(&app),
        ["files", "history"],
        "the Files left aside has Files and History, as the mockup draws"
    );
    assert_eq!(
        app.region().left_tab,
        "files",
        "the project files tree is the tab showing"
    );
    assert!(
        paints_text(&ctx, &mut app, "Properties")?,
        "the right aside is Properties"
    );
    Ok(())
}

#[test]
fn a_newcomer_reads_the_project_files_tree_and_opens_the_design() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    for words in [
        "DESIGN",
        "PROJECT LIBRARY",
        "ATTACHED FILES",
        "MADE FILES",
        "Nothing made yet",
    ] {
        assert!(
            paints_text(&ctx, &mut app, &words.to_lowercase())?
                || paints_text(&ctx, &mut app, words)?
                || paints_text(&ctx, &mut app, &capitalised(words))?,
            "the files tree shows {words}"
        );
    }
    tap_id(&ctx, &mut app, "button:beta.pcbcraft")?;
    assert_eq!(
        app.tab,
        Tab::Schematic,
        "clicking the design file opens the drawing"
    );
    Ok(())
}

/// "PROJECT LIBRARY" as "Project library".
fn capitalised(words: &str) -> String {
    let lower = words.to_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

#[test]
fn a_newcomer_reopens_a_recent_project() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    authoring::tests::tap(&ctx, &mut app, "alpha")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.tab, Tab::Files, "one click only picks it");
    assert_eq!(app.files_home.selected(), Some(files[0].as_str()));
    frame(
        &ctx,
        &mut app,
        vec![key(egui::Key::Enter)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.path, files[0], "Enter opens the picked project");
    assert_eq!(app.tab, Tab::Schematic, "and takes you to the drawing");
    Ok(())
}

#[test]
fn a_newcomer_moves_through_recent_projects_with_the_arrow_keys() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    let first = app
        .files_listed()
        .first()
        .cloned()
        .ok_or("no recent project")?;
    for expected in [first.clone(), files[0].clone()] {
        frame(
            &ctx,
            &mut app,
            vec![key(egui::Key::ArrowDown)],
            egui::Modifiers::NONE,
        );
        assert_eq!(app.files_home.selected(), Some(expected.as_str()));
    }
    Ok(())
}

#[test]
fn a_newcomer_saves_and_exports_from_the_files_tab() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    let out = tempfile::tempdir().map_err(|e| e.to_string())?;
    app.make_dir = out.path().to_string_lossy().into_owned();
    app.path = files[1].clone();
    authoring::tests::tap(&ctx, &mut app, "Save")?;
    assert!(
        std::path::Path::new(&files[1]).exists(),
        "Save writes the project: {}",
        app.message
    );
    authoring::tests::tap(&ctx, &mut app, "Export")?;
    assert_eq!(app.files_home.page, files_home::Page::Export);
    for words in ["COMMON", "Bill of materials"] {
        assert!(paints_text(&ctx, &mut app, words)?, "Export lists {words}");
    }
    authoring::tests::tap(&ctx, &mut app, "Bill of materials")?;
    assert!(
        app.edit.dialog.open,
        "a format opens the same Export dialog"
    );
    authoring::tests::tap(&ctx, &mut app, "Export")?;
    assert!(
        out.path().join("bom.csv").exists(),
        "the dialog writes the bill: {}",
        app.message
    );
    Ok(())
}

#[test]
fn a_newcomer_opens_a_project_from_the_open_page() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    app.change_tab(Tab::Pcb);
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::O,
            physical_key: Some(egui::Key::O),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        egui::Modifiers::COMMAND,
    );
    assert_eq!(app.tab, Tab::Files, "Ctrl+O works from any tab");
    assert_eq!(app.files_home.page, files_home::Page::Open);
    app.files_home.set_typed_for_test(&files[1]);
    authoring::tests::tap(&ctx, &mut app, "Open file")?;
    assert_eq!(app.path, files[1], "the typed project opens");
    Ok(())
}

#[test]
fn a_newcomer_walks_every_button_of_the_files_page() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    for (control, page, in_tool_bar) in [
        ("button:Import", files_home::Page::Import, true),
        ("button:Open", files_home::Page::Open, true),
        (
            "button:Replace from SVG or DXF",
            files_home::Page::Import,
            false,
        ),
        ("button:Export", files_home::Page::Export, true),
    ] {
        if in_tool_bar {
            tap_strip(&ctx, &mut app, control)?;
        } else {
            tap_id(&ctx, &mut app, control)?;
        }
        assert_eq!(app.files_home.page, page, "{control} opens its page");
        tap_id(&ctx, &mut app, "button:Back to project")?;
        assert_eq!(
            app.files_home.page,
            files_home::Page::Home,
            "Back returns to the project"
        );
    }
    tap_id(&ctx, &mut app, "button:Open Manufacture")?;
    assert_eq!(app.tab, Tab::PlotFiles, "Open Manufacture opens that tab");
    app.change_tab(Tab::Files);
    tap_strip(&ctx, &mut app, "button:Open sample project")?;
    assert!(
        !app.project.components.is_empty(),
        "the sample project is loaded: {}",
        app.message
    );
    tap_strip(&ctx, &mut app, "button:New")?;
    assert!(
        app.project.components.is_empty(),
        "New leaves a blank project: {}",
        app.message
    );
    assert_eq!(app.tab, Tab::Schematic, "and takes you to the drawing");
    Ok(())
}

#[test]
fn a_newcomer_closes_a_project_from_the_file_menu() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    authoring::tests::tap(&ctx, &mut app, "File")?;
    authoring::tests::tap(&ctx, &mut app, "Close project")?;
    assert!(
        app.project.components.is_empty(),
        "a saved project closes at once: {}",
        app.message
    );
    Ok(())
}

#[test]
fn a_newcomer_edits_the_project_properties_on_the_files_tab() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    type_into(&ctx, &mut app, "textinput:Project name", "Bench supply")?;
    assert_eq!(
        app.project.name, "Bench supply",
        "the name is stored: {}",
        app.message
    );
    type_into(&ctx, &mut app, "textinput:Project author", "Sam")?;
    assert_eq!(
        app.project.meta.get("author").map(String::as_str),
        Some("Sam"),
        "the author is stored: {}",
        app.message
    );
    type_into(&ctx, &mut app, "textinput:Project notes", "Rev B")?;
    assert_eq!(
        app.project.meta.get("notes").map(String::as_str),
        Some("Rev B"),
        "the notes are stored: {}",
        app.message
    );
    authoring::tests::tap(&ctx, &mut app, "mil")?;
    assert_eq!(
        app.project.unit, "mil",
        "the units are stored: {}",
        app.message
    );
    for section in ["button:General", "button:Shape", "button:Layers"] {
        tap_id(&ctx, &mut app, section)?;
        tap_id(&ctx, &mut app, section)?;
    }
    assert!(
        paints_text(&ctx, &mut app, "Copper layers")?,
        "a section folds and opens again: {}",
        app.message
    );
    Ok(())
}

#[test]
fn a_newcomer_opens_the_design_file_of_a_project_that_has_no_file_yet() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let mut app = App::create(
        session_with(&recents.config),
        Preferences::default(),
        None,
        None,
    );
    app.refresh();
    app.tool_call("sample_design", json!({}));
    app.change_tab(Tab::Files);
    let ctx = egui::Context::default();
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    for words in ["design.pcbcraft", "Unsaved changes"] {
        assert!(
            paints_text(&ctx, &mut app, words)?,
            "the tree shows {words}"
        );
    }
    tap_id(&ctx, &mut app, "button:design.pcbcraft")?;
    assert_eq!(
        app.tab,
        Tab::Schematic,
        "the design file opens the drawing: {}",
        app.message
    );
    Ok(())
}

#[test]
fn a_newcomer_opens_project_settings_from_the_files_page_and_visits_every_tab() -> Result<(), String>
{
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    tap_id(&ctx, &mut app, "button:Project settings")?;
    assert!(
        app.project_settings.open,
        "the button opens the dialog: {}",
        app.message
    );
    for (tab, name) in [
        ("tab:Design rules", "Fabrication preset"),
        ("tab:Net classes", "No net classes yet"),
        ("tab:Electrical rules", "Pin connections"),
        ("tab:Machines", "Machines in this project"),
        ("tab:Title block", "Printed on every sheet"),
        ("tab:Builds", "New build"),
        ("tab:Board", "Board shape"),
    ] {
        tap_id(&ctx, &mut app, tab)?;
        assert!(
            paints_text(&ctx, &mut app, name)?,
            "{tab} shows {name}: {}",
            app.message
        );
    }
    tap_id(&ctx, &mut app, "tab:Design rules")?;
    type_into(&ctx, &mut app, "spinbutton:Clearance", "0.45")?;
    assert_eq!(
        app.project.board.clearance, 0.45,
        "an edit in the dialog is stored: {}",
        app.message
    );
    authoring::tests::tap(&ctx, &mut app, "Save")?;
    assert!(!app.project_settings.open, "Save closes the dialog");
    assert_eq!(
        app.project.board.clearance, 0.45,
        "the edit stays after Save"
    );
    Ok(())
}

#[test]
fn a_newcomer_with_no_recent_projects_is_offered_to_open_one() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let mut app = App::create(
        session_with(&recents.config),
        Preferences::default(),
        None,
        None,
    );
    app.refresh();
    app.change_tab(Tab::Files);
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    tap_id(&ctx, &mut app, "button:Open a project")?;
    assert_eq!(
        app.files_home.page,
        files_home::Page::Open,
        "the empty list sends the person to the folder browser"
    );
    Ok(())
}

/// The sorted names inside the settings folder the environment points at,
/// or `None` when the machine has none. Read only: the story compares the
/// listing before and after its work to prove the suite wrote nothing there.
fn real_settings_names() -> Result<Option<Vec<String>>, String> {
    let folder = match pcbcraft_engine::user_config::UserConfig::from_environment().folder() {
        Some(folder) => folder.to_path_buf(),
        None => return Ok(None),
    };
    let entries = match std::fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(_) => return Ok(None),
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(Some(names))
}

/// A newcomer saves two designs through the Files workspace. Everything the
/// app remembers about them lands in the settings folder that session was
/// given, and the real settings folder on the machine is left exactly as it
/// was, so a full test run can never disturb a person's own settings.
#[test]
fn a_newcomer_saves_designs_and_the_real_settings_folder_is_untouched() -> Result<(), String> {
    // Read only, to compare afterwards; the entry point rule for
    // from_environment keeps this the one sanctioned way to name the folder.
    let before = real_settings_names()?;
    let recents = IsolatedRecents::new()?;
    let (_ctx, app, files) = files_tab(&recents)?;
    assert!(
        app.recent_designs.iter().any(|seen| seen == &files[1]),
        "the design just saved is remembered in the session's own folder"
    );
    assert!(
        recents
            .config
            .file("recent-designs.json")
            .map(|path| path.starts_with(recents.dir.path()))
            .unwrap_or(false),
        "the remembered list lives under the session's own folder"
    );
    assert_eq!(
        real_settings_names()?,
        before,
        "the real settings folder gained nothing while the suite ran"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_a_spinner_while_a_big_project_opens() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    ctx.enable_accesskit();

    assert!(
        !paints_text(&ctx, &mut app, "Reading the file")?,
        "the loading view is hidden when no open is in progress"
    );
    assert!(
        paints_text_tall(&ctx, &mut app, "Recent projects")?,
        "the normal Files page shows when no open is in progress"
    );

    app.files_home.loading_step = Some((1, 4));
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let access = output
        .platform_output
        .accesskit_update
        .as_ref()
        .ok_or_else(|| "missing accesskit update while loading".to_owned())?;
    assert!(
        access
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Opening project")),
        "the loading view has an accessible name"
    );
    let bar_value = access
        .nodes
        .iter()
        .find_map(|(_, node)| {
            (node.role() == egui::accesskit::Role::ProgressIndicator)
                .then(|| node.numeric_value())
                .flatten()
        })
        .ok_or_else(|| "the loading view shows a progress bar".to_owned())?;
    assert!(
        (bar_value - 0.25).abs() < 1e-4,
        "step 1 of 4 sets the progress bar to 0.25, got {bar_value}"
    );
    assert!(
        paints_text(&ctx, &mut app, "Building the design")?,
        "the loading view shows the status line for the active step"
    );

    app.files_home.loading_step = None;
    assert!(
        !paints_text(&ctx, &mut app, "Building the design")?,
        "the loading view hides again once opening finishes"
    );
    assert!(
        paints_text_tall(&ctx, &mut app, "Recent projects")?,
        "the Files page returns once opening finishes"
    );
    Ok(())
}

#[test]
fn a_newcomer_reads_what_the_app_is_doing_while_it_loads() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    ctx.enable_accesskit();

    let steps = [
        (0usize, 0.0_f64, "Reading the file"),
        (1usize, 0.25_f64, "Building the design"),
        (2usize, 0.5_f64, "Preparing the board"),
        (3usize, 0.75_f64, "Drawing"),
    ];
    for (step, expected_bar, expected_line) in steps {
        app.files_home.loading_step = Some((step, 4));
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let access = output
            .platform_output
            .accesskit_update
            .as_ref()
            .ok_or_else(|| format!("missing accesskit update at step {step}"))?;
        let has_live_line = access.nodes.iter().any(|(_, node)| {
            node.label() == Some(expected_line)
                && node.live() == Some(egui::accesskit::Live::Polite)
        });
        assert!(
            has_live_line,
            "step {step} exposes '{expected_line}' as a polite live region for screen readers"
        );
        let bar_value = access
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == egui::accesskit::Role::ProgressIndicator)
                    .then(|| node.numeric_value())
                    .flatten()
            })
            .ok_or_else(|| format!("missing progress bar at step {step}"))?;
        assert!(
            (bar_value - expected_bar).abs() < 1e-4,
            "step {step} progress bar expected {expected_bar}, got {bar_value}"
        );
        assert!(
            paints_text(&ctx, &mut app, expected_line)?,
            "step {step} paints '{expected_line}'"
        );
    }
    Ok(())
}

#[test]
fn a_newcomer_reads_the_four_counts_on_the_files_page() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    let settled = waits_until(&ctx, &mut app, |app| !app.checking());
    assert!(
        settled,
        "board checks finish before the Checks card is read"
    );
    let parts = app.project.components.len();
    let nets = app.project.nets.len();
    assert!(parts > 0, "the sample design has parts to count");
    assert!(nets > 0, "the sample design has nets to count");
    let (errors, warnings) = app.findings().counts().strip();
    let checks = if errors > 0 {
        errors.to_string()
    } else if warnings > 0 {
        warnings.to_string()
    } else {
        "0".to_owned()
    };
    let view = crate::shape_preview::view_of(&app.project.board);
    let shape_detail = t!(
        "files.shape.detail",
        corners = app
            .catalog
            .plural("files.shape.corners", view.corners as u64),
        cutouts = app
            .catalog
            .plural("files.shape.cutouts", view.cutouts.len() as u64),
        holes = app
            .catalog
            .plural("files.shape.holes", view.holes.len() as u64)
    );
    for (caption, value) in [
        (t!("files.stat.parts"), parts.to_string()),
        (t!("files.stat.nets"), nets.to_string()),
        (t!("files.stat.checks"), checks),
        (t!("files.card.shape"), shape_detail),
    ] {
        assert!(
            card_shows_value(&ctx, &mut app, &caption, &value)?,
            "the {caption} card shows {value}, not another number on the page"
        );
    }
    Ok(())
}

#[test]
fn a_newcomer_opens_a_recent_project_from_the_files_page() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    authoring::tests::tap(&ctx, &mut app, "alpha")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.tab, Tab::Files, "one click only selects the row");
    assert_eq!(
        app.files_home.selected(),
        Some(files[0].as_str()),
        "one click selects the row"
    );
    tap_recent_row_open(&ctx, &mut app, "alpha")?;
    assert_eq!(
        app.path, files[0],
        "Open on the row loads the project you picked"
    );
    assert_eq!(app.tab, Tab::Schematic, "and takes you to the drawing");
    Ok(())
}

#[test]
fn a_newcomer_opens_the_files_open_page_from_the_file_menu() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    authoring::tests::tap(&ctx, &mut app, "File")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    tap_file_menu_item(&ctx, &mut app, &t!("menu.file.open"))?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        app.tab,
        Tab::Files,
        "File > Open keeps you on the Files tab"
    );
    assert_eq!(
        app.files_home.page,
        files_home::Page::Open,
        "File > Open shows the same page as the tool bar Open control"
    );
    Ok(())
}

#[test]
fn a_newcomer_runs_a_command_from_the_files_page_and_gets_the_menu_result() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, files) = files_tab(&recents)?;
    app.path = files[1].clone();
    type_into(&ctx, &mut app, "textinput:Project name", "From toolbar")?;
    let revision_before_toolbar_save = app.revision;
    app.message.clear();
    tap_strip(&ctx, &mut app, "button:Save")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        app.message.starts_with("Saved to"),
        "Save on the tool bar answers when the message was cleared: {}",
        app.message
    );
    assert_eq!(
        app.saved_revision,
        Some(revision_before_toolbar_save),
        "Save on the tool bar records the revision"
    );
    let on_disk_toolbar =
        pcbcraft_io::load(std::path::Path::new(&files[1])).map_err(|e| e.to_string())?;
    assert_eq!(
        on_disk_toolbar.name, "From toolbar",
        "the tool bar save wrote the project name to disk"
    );
    type_into(&ctx, &mut app, "textinput:Project name", "From menu")?;
    assert_ne!(
        app.saved_revision,
        Some(app.revision),
        "the edit is unsaved before File > Save"
    );
    let revision_before_menu_save = app.revision;
    app.message.clear();
    authoring::tests::tap(&ctx, &mut app, "File")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    tap_file_menu_item(&ctx, &mut app, "Save")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        app.message.starts_with("Saved to"),
        "File > Save answers when the message was cleared: {}",
        app.message
    );
    assert_eq!(
        app.saved_revision,
        Some(revision_before_menu_save),
        "File > Save records the revision"
    );
    let on_disk = pcbcraft_io::load(std::path::Path::new(&files[1])).map_err(|e| e.to_string())?;
    assert_eq!(
        on_disk.name, "From menu",
        "the menu save wrote the project name to disk"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_no_made_files_and_taps_the_button_to_manufacture() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    assert!(
        paints_text(&ctx, &mut app, "Nothing made yet")?,
        "Made files explains that nothing was generated yet"
    );
    tap_id(&ctx, &mut app, "button:Open Manufacture")?;
    assert_eq!(
        app.tab,
        Tab::PlotFiles,
        "the Next card sends you to Manufacture"
    );
    Ok(())
}

#[test]
fn a_newcomer_clicks_the_checks_card_and_the_findings_sheet_opens() -> Result<(), String> {
    let recents = IsolatedRecents::new()?;
    let (ctx, mut app, _) = files_tab(&recents)?;
    // Findings is the default tab, so start on another one.
    app.region().bottom_tab = "console".to_owned();
    tap_stat_card_control(
        &ctx,
        &mut app,
        &t!("files.stat.checks"),
        "button:Open Findings",
    )?;
    assert!(
        app.region().bottom_open,
        "the Checks card opens the Findings sheet"
    );
    assert_eq!(
        app.region().bottom_tab,
        "findings",
        "the Checks card selects the Findings tab, not Output or Console"
    );
    Ok(())
}
