//! Stories for the secondary tool bar under the tab nav on each work area.
use super::super::*;
use super::layers::pcb_app;
use super::support::*;
use crate::selection::Selection;
use crate::theme::{self, BAR_HEIGHT};
use egui::accesskit::Role;
use std::sync::atomic::{AtomicUsize, Ordering};

fn sample_app() -> (egui::Context, App) {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    (ctx, app)
}

fn tool_bar_rect(ctx: &egui::Context) -> Result<egui::Rect, String> {
    egui::containers::panel::PanelState::load(ctx, egui::Id::new("tool-bar"))
        .map(|s| s.outer_rect)
        .ok_or_else(|| "the secondary tool bar panel is missing".to_string())
}

fn paints_on_tool_strip(ctx: &egui::Context, app: &mut App, needle: &str) -> Result<bool, String> {
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    Ok(output.shapes.iter().any(|shape| {
        if let egui::Shape::Text(text) = &shape.shape {
            text.pos.y < TOOL_BAR_BOTTOM && text.galley.text().contains(needle)
        } else {
            false
        }
    }))
}

/// Every line of text painted this frame, for failure messages.
fn painted(ctx: &egui::Context, app: &mut App) -> String {
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// True when a tool bar control with `label` is painted and can be pressed.
fn toolbar_control_enabled(
    ctx: &egui::Context,
    app: &mut App,
    label: &str,
) -> Result<bool, String> {
    if !paints_on_tool_strip(ctx, app, label)? {
        return Err(format!(
            "{label} is not on the tool bar: {}",
            painted(ctx, app)
        ));
    }
    let label = super::audit::fold_label(label);
    Ok(super::audit::controls(ctx, app).into_iter().any(|c| {
        c.enabled
            && c.id
                .as_deref()
                .is_some_and(|id| id.split_once(':').is_some_and(|(_, name)| name == label))
    }))
}

fn toolbar_control_names(ctx: &egui::Context, app: &mut App) -> Result<Vec<String>, String> {
    let bar = tool_bar_rect(ctx)?;
    let out = frame(ctx, app, vec![], egui::Modifiers::NONE);
    let Some(update) = &out.platform_output.accesskit_update else {
        return Err("no accessibility tree for the tool bar".to_string());
    };
    let mut names = Vec::new();
    for (_, node) in &update.nodes {
        if !crate::a11y::audit::needs_name(node.role()) {
            continue;
        }
        let Some(b) = node.bounds() else {
            continue;
        };
        let center_y = ((b.y0 + b.y1) / 2.0) as f32;
        if center_y < bar.top() || center_y > bar.bottom() {
            continue;
        }
        if let Some(name) = node.label()
            && !name.trim().is_empty()
        {
            names.push(name.trim().to_owned());
        }
    }
    Ok(names)
}

#[test]
fn schematic_tab_shows_correct_tools() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Schematic);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in [
        "Select",
        "Move",
        "Wire",
        "No connect",
        "Draw",
        "Text",
        "Add",
        "Measure",
    ] {
        assert!(
            paints_on_tool_strip(&ctx, &mut app, label)?,
            "the Schematic tool bar shows {label}"
        );
    }
    Ok(())
}

#[test]
fn layout_tab_shows_correct_tools() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Pcb);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["Select", "Route", "Via", "Keepout", "Measure"] {
        assert!(
            paints_on_tool_strip(&ctx, &mut app, label)?,
            "the Layout tool bar shows {label}"
        );
    }
    assert!(
        on_screen(&ctx, &mut app, "icon:tool-box"),
        "the Layout strip keeps shape tools on the row"
    );
    Ok(())
}

#[test]
fn files_tab_shows_correct_tools() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Files);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["New", "Open", "Save", "Import", "Export"] {
        assert!(
            paints_on_tool_strip(&ctx, &mut app, label)?,
            "the Files tool bar shows {label}"
        );
    }
    Ok(())
}

#[test]
fn three_d_tab_shows_correct_tools() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Board3d);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for icon in ["rotate", "view-front", "view-side", "fit"] {
        assert!(
            on_screen(&ctx, &mut app, &format!("icon:{icon}")),
            "the 3D tool bar shows {icon}"
        );
    }
    Ok(())
}

#[test]
fn a_newcomer_keeps_a_selected_output_after_export_on_the_manufacture_tool_bar()
-> Result<(), String> {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!(
        "pcbcraft-mfg-toolbar-{}-{call}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let (ctx, mut app) = pcb_app();
    app.make_dir = folder.to_string_lossy().into_owned();
    app.run(
        "artifact.add",
        json!({"name": "Top copper plot", "kind": "copper_plot", "path": "pcb-F.Cu.gbr", "layers": ["F.Cu"]}),
    );
    app.refresh();
    let copper = app
        .project
        .artifacts
        .iter()
        .find(|a| a.kind == "copper_plot")
        .map(|a| a.id)
        .ok_or("the copper plot record should exist")?;
    let want = Selection::Artifact(format!("copper_plot:{copper}"));
    app.change_tab(Tab::PlotFiles);
    app.select_subject(want.clone());
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        toolbar_control_enabled(&ctx, &mut app, "Export")?,
        "Export is enabled with a picked output: {}",
        app.message
    );
    tap_id(&ctx, &mut app, "button:Export")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        app.subject, want,
        "export from the tool bar keeps the artifact selected: {}",
        app.message
    );
    assert!(
        toolbar_control_enabled(&ctx, &mut app, "Export")?,
        "Export stays enabled after writing: {}",
        app.message
    );
    let _ = std::fs::remove_dir_all(folder);
    Ok(())
}

#[test]
fn manufacture_tab_shows_correct_tools() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::PlotFiles);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in [
        "Generate all",
        "Add output",
        "Panelize",
        "Machine picker",
        "Run",
        "Export",
        "Preview",
    ] {
        assert!(
            paints_on_tool_strip(&ctx, &mut app, label)?,
            "the Manufacture tool bar shows {label}"
        );
    }
    Ok(())
}

#[test]
fn active_tool_has_copper_styling() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Pcb);
    tap_strip(&ctx, &mut app, "icon:tool-route")?;
    let tint = theme::tokens(&ctx).copper_tint;
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let painted = output.shapes.iter().any(|shape| {
        if let egui::Shape::Rect(rect) = &shape.shape {
            rect.rect.center().y < TOOL_BAR_BOTTOM && rect.fill == tint && rect.rect.width() > 24.0
        } else {
            false
        }
    });
    assert!(
        painted,
        "the armed Route tool wears the copper tint on the strip"
    );
    Ok(())
}

#[test]
fn keyboard_shortcuts_still_work() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Pcb);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    key(&ctx, &mut app, egui::Key::V);
    assert!(
        matches!(app.tool, Tool::Via),
        "V still arms Via from the keyboard"
    );
    key(&ctx, &mut app, egui::Key::X);
    assert!(
        matches!(app.tool, Tool::Route(_)),
        "X still arms Route from the keyboard"
    );
    key(&ctx, &mut app, egui::Key::Escape);
    assert!(
        matches!(app.tool, Tool::Select),
        "Escape still returns to Select"
    );
    Ok(())
}

#[test]
fn toolbar_buttons_have_accessible_names() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::PlotFiles);
    app.run(
        "artifact.add",
        json!({"name": "Top copper plot", "kind": "copper_plot", "path": "pcb-F.Cu.gbr", "layers": ["F.Cu"]}),
    );
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let names = toolbar_control_names(&ctx, &mut app)?;
    assert!(
        names.iter().any(|n| n.contains("Generate all")),
        "Generate all is named for screen readers: {names:?}"
    );
    for name in &names {
        assert!(!name.is_empty(), "every toolbar control has a name");
    }
    let unnamed: usize = {
        let out = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        out.platform_output
            .accesskit_update
            .as_ref()
            .map(|u| {
                u.nodes
                    .iter()
                    .filter(|(_, n)| {
                        n.role() == Role::Button
                            && n.label().unwrap_or_default().trim().is_empty()
                            && n.bounds()
                                .is_some_and(|b| (((b.y0 + b.y1) / 2.0) as f32) < TOOL_BAR_BOTTOM)
                    })
                    .count()
            })
            .unwrap_or(0)
    };
    assert_eq!(
        unnamed, 0,
        "no unnamed buttons sit on the Manufacture tool bar"
    );
    Ok(())
}

#[test]
fn secondary_toolbar_is_forty_pixels_high() -> Result<(), String> {
    let (ctx, mut app) = sample_app();
    app.change_tab(Tab::Schematic);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bar = tool_bar_rect(&ctx)?;
    assert!(
        (bar.height() - BAR_HEIGHT).abs() < 0.5,
        "the tool bar is {} px high, expected {}",
        bar.height(),
        BAR_HEIGHT
    );
    Ok(())
}
