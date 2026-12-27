//! Story: making a board on a galvo fiber laser.
use super::super::*;
use super::support::*;

/// A newcomer opens Manufacture and writes the laser files with one button.
#[test]
fn a_newcomer_writes_the_fiber_laser_files() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    if !app.open_showcase() {
        return Err(format!("the showcase did not open: {}", app.message));
    }
    app.home_open = false;
    let folder = std::env::temp_dir().join(format!("pcbcraft-laser-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    app.make_dir = folder.to_string_lossy().into_owned();
    let ctx = egui::Context::default();
    app.change_tab(Tab::PlotFiles);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        scrolled_to(&ctx, &mut app, "Fiber laser")?,
        "the outputs list has a fiber laser group"
    );
    authoring::tests::tap(&ctx, &mut app, "Fiber laser")?;
    // The group slides open over a few frames.
    for _ in 0..20 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(
        scrolled_to(&ctx, &mut app, "Write laser files")?,
        "the outputs list offers the laser files"
    );
    authoring::tests::tap(&ctx, &mut app, "Write laser files")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let written = folder.join("fiber-laser");
    let job = std::fs::read_to_string(written.join("laser-job.lcproj"))
        .map_err(|e| format!("{e}: {}", app.message))?;
    assert!(job.contains("outline-cut"), "the board is cut out");
    let notes =
        std::fs::read_to_string(written.join("laser-notes.txt")).map_err(|e| e.to_string())?;
    assert!(notes.contains("ComMarker B6 MOPA 60 W"), "{notes}");
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}
