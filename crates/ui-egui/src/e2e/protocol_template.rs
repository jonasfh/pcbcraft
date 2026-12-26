//! Apply protocol template from a net row in the Layers tree.
//!
//! Context: issue #410.
use super::super::*;
use super::board::right_click;
use super::support::*;

fn usb_connections(ctx: &egui::Context, app: &mut App) {
    for name in ["USB_D+", "USB_D-"] {
        app.tool_call("net.create", json!({"name": name}));
    }
    app.refresh();
    app.change_tab(Tab::Pcb);
    frame(ctx, app, vec![], egui::Modifiers::NONE);
    open_tree_row(ctx, app, "nets");
    frame(ctx, app, vec![], egui::Modifiers::NONE);
}

fn open_dialog(ctx: &egui::Context, app: &mut App) -> Result<(), String> {
    assert!(
        scrolled_to(ctx, app, "USB_D+")?,
        "the tree lists the USB nets"
    );
    let row = text_at(ctx, app, "USB_D+").ok_or("USB_D+ row position")?;
    right_click(ctx, app, row);
    authoring::tests::tap(ctx, app, "Apply protocol template")?;
    for _ in 0..3 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    }
    Ok(())
}

fn text_at(ctx: &egui::Context, app: &mut App, label: &str) -> Option<egui::Pos2> {
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    for shape in &output.shapes {
        if let egui::Shape::Text(text) = &shape.shape
            && text.galley.text() == label
        {
            return Some(text.pos + text.galley.size() / 2.0);
        }
    }
    None
}

#[test]
fn a_newcomer_picks_usb_2_0_and_gets_the_net_class_and_required_parts() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    let ctx = egui::Context::default();
    usb_connections(&ctx, &mut app);
    open_dialog(&ctx, &mut app)?;
    assert!(
        app.protocol_template.open,
        "the menu opened the dialog"
    );
    for words in [
        "USB 2.0 HS",
        "Differential impedance",
        "Pair skew",
        "Required parts",
        "Series resistor",
        "ESD protection",
    ] {
        assert!(
            paints_text(&ctx, &mut app, words)?,
            "the dialog shows {words}"
        );
    }
    let status_words = ["Found", "Missing", "Optional"];
    assert!(
        status_words
            .iter()
            .any(|word| paints_text(&ctx, &mut app, word).unwrap_or(false)),
        "companion rows show a text status label"
    );
    if paints_text(&ctx, &mut app, "Missing")? {
        authoring::tests::tap(&ctx, &mut app, "Skip")?;
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert!(
            paints_text(&ctx, &mut app, "Skip")?,
            "Skip is a word label on the row"
        );
    }
    authoring::tests::tap(&ctx, &mut app, "USB 2.0 FS")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        paints_text(&ctx, &mut app, "USB 2.0 FS")?,
        "the template control can switch to full speed"
    );
    authoring::tests::tap(&ctx, &mut app, "Apply template")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        app.project.net_classes.len(),
        1,
        "the USB class was added: {}",
        app.message
    );
    assert_eq!(app.project.net_classes[0].name, "USB");
    assert_eq!(
        app.project.board.diff_pairs.len(),
        1,
        "one differential pair was added"
    );
    assert_eq!(
        app.project.board.diff_pairs[0].target_impedance,
        Some(90.0)
    );
    Ok(())
}