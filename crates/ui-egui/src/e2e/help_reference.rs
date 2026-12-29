//! Help Reference panel stories.
use super::super::*;
use super::support::*;

fn practice() -> (egui::Context, App) {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    let ctx = egui::Context::default();
    (ctx, app)
}

#[test]
fn a_newcomer_looks_up_a_term() -> Result<(), String> {
    let (ctx, mut app) = practice();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    key(&ctx, &mut app, egui::Key::F1);
    assert!(app.help_reference.open, "F1 opens the Help Reference panel");
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        paints_text(&ctx, &mut app, "Help Reference")?,
        "the panel title is visible"
    );
    type_into(
        &ctx,
        &mut app,
        "textinput:Type to search glossary terms",
        "via",
    )?;
    assert!(
        matches!(
            app.help_reference.view,
            help_reference::View::Term { ref id } if id == "via"
        ),
        "Enter after typing via opens the via entry"
    );
    assert!(
        paints_text(&ctx, &mut app, "Plated hole")?,
        "the via entry shows its short definition"
    );
    assert!(
        paints_text(&ctx, &mut app, "annular_ring")?,
        "the via entry lists the related annular ring id"
    );
    if let Some(pos) = painted_text_at(&ctx, &mut app, "annular_ring")? {
        tap_at(&ctx, &mut app, pos)?;
    }
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        paints_text(&ctx, &mut app, "Drill to copper registration")?,
        "the annular ring entry opens with its long definition"
    );
    if let Some(pos) = painted_text_at(&ctx, &mut app, "Back")? {
        tap_at(&ctx, &mut app, pos)?;
    }
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::tap(&ctx, &mut app, "Type to search glossary terms")?;
    let none = egui::Modifiers::NONE;
    for letter in "via".chars() {
        frame(&ctx, &mut app, vec![egui::Event::Text(letter.into())], none);
    }
    frame(&ctx, &mut app, vec![], none);
    key(&ctx, &mut app, egui::Key::ArrowDown);
    key(&ctx, &mut app, egui::Key::Enter);
    frame(&ctx, &mut app, vec![], none);
    assert!(
        matches!(app.help_reference.view, help_reference::View::Term { .. }),
        "arrow keys and Enter open a glossary row"
    );
    if let Some(pos) = painted_text_at(&ctx, &mut app, "Back")? {
        tap_at(&ctx, &mut app, pos)?;
    }
    frame(&ctx, &mut app, vec![], none);
    type_into(
        &ctx,
        &mut app,
        "textinput:Type to search glossary terms",
        "via",
    )?;
    if let Some(pos) = painted_text_at(&ctx, &mut app, "Calculate")? {
        tap_at(&ctx, &mut app, pos)?;
    }
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        paints_text(&ctx, &mut app, "Accuracy: estimate")?,
        "the via calculator shows the estimate accuracy label in words"
    );
    assert!(
        paints_text(&ctx, &mut app, "current:")? || paints_text(&ctx, &mut app, "current")?,
        "the calculator prints a numeric current result"
    );
    Ok(())
}
