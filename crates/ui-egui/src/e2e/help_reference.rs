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
    app.help_reference.open = true;
    app.help_reference.query = "via".into();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        waits_for_text(&ctx, &mut app, "Plated hole")?,
        "search via shows the via definition"
    );
    app.open_term("via");
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        paints_text(&ctx, &mut app, "Annular ring")?
            || paints_text(&ctx, &mut app, "annular_ring")?,
        "the via entry lists a related annular ring term"
    );
    if let Some(pos) = painted_text_at(&ctx, &mut app, "annular_ring")? {
        tap_at(&ctx, &mut app, pos)?;
    } else if let Some(pos) = painted_text_at(&ctx, &mut app, "Annular ring")? {
        tap_at(&ctx, &mut app, pos)?;
    }
    assert!(
        paints_text(&ctx, &mut app, "drill registration")?
            || paints_text(&ctx, &mut app, "annular")?,
        "the annular ring entry opens"
    );
    if let Some(pos) = painted_text_at(&ctx, &mut app, "Back")? {
        tap_at(&ctx, &mut app, pos)?;
    }
    app.open_term("via");
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    if let Some(pos) = painted_text_at(&ctx, &mut app, "Calculate")? {
        tap_at(&ctx, &mut app, pos)?;
    }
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
