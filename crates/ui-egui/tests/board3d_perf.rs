//! 3D software renderer benchmark for large boards (issue 367).

use pcbcraft_doc::Project;
use pcbcraft_io::{MeshLayers, bench_project_600_parts, board_mesh};

const BASELINE_MS: u64 = 9000;
const REGRESSION_RATIO: f64 = 1.30;

fn six_hundred_part_mesh() -> Result<pcbcraft_io::BoardMesh, String> {
    let project = bench_project_600_parts();
    let mesh = board_mesh(&project, MeshLayers::default())?;
    let bodies = mesh
        .parts
        .iter()
        .filter(|p| p.kind == pcbcraft_io::PartKind::Body)
        .count();
    if bodies < 600 {
        return Err(format!("expected 600 bodies, got {bodies}"));
    }
    Ok(mesh)
}

fn assert_render_within_baseline(
    mesh: &pcbcraft_io::BoardMesh,
    basis: &pcbcraft_ui_egui::board3d::BenchBasis,
    band_threads: usize,
    label: &str,
) -> Result<(), String> {
    let start = pcbcraft_clock::instant_now();
    let _ = pcbcraft_ui_egui::board3d::bench_render(mesh, basis, 800, 600, band_threads);
    let elapsed = start.elapsed().as_millis() as u64;
    let limit = regression_limit_ms();
    println!("{label}: {elapsed} ms (regression gate {limit} ms)");
    if elapsed > limit {
        return Err(format!(
            "{label} took {elapsed} ms, above the {limit} ms gate (baseline {BASELINE_MS} ms + 30%)"
        ));
    }
    Ok(())
}

#[test]
fn six_hundred_parts_render_stays_within_the_baseline() -> Result<(), String> {
    let mesh = six_hundred_part_mesh()?;
    let basis = bench_camera();
    assert_render_within_baseline(&mesh, &basis, 1, "single-threaded 3D render")?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let start = pcbcraft_clock::instant_now();
        let _ = pcbcraft_ui_egui::board3d::bench_render(&mesh, &basis, 800, 600, 0);
        let elapsed = start.elapsed().as_millis();
        println!(
            "default-thread 3D render: {elapsed} ms (informational; only the single-thread run is gated)"
        );
    }
    Ok(())
}

#[test]
fn small_board_picture_is_unchanged_between_serial_and_parallel() -> Result<(), String> {
    let mesh = board_mesh(&Project::default(), MeshLayers::default())?;
    let basis = centred_default_board_camera();
    let serial = pcbcraft_ui_egui::board3d::bench_render(&mesh, &basis, 200, 150, 1);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let parallel = pcbcraft_ui_egui::board3d::bench_render(&mesh, &basis, 200, 150, 4);
        if serial.pixels != parallel.pixels {
            return Err("parallel band rasterising changed pixels on a small board".into());
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn parallel_rasterising_matches_single_thread_on_large_boards() -> Result<(), String> {
    let mesh = board_mesh(&bench_project_600_parts(), MeshLayers::default())?;
    let basis = bench_camera();
    let serial = pcbcraft_ui_egui::board3d::bench_render(&mesh, &basis, 120, 90, 1);
    let parallel = pcbcraft_ui_egui::board3d::bench_render(&mesh, &basis, 120, 90, 4);
    if serial.pixels != parallel.pixels {
        return Err("parallel bands must match a single-threaded render".into());
    }
    Ok(())
}

fn regression_limit_ms() -> u64 {
    ((BASELINE_MS as f64) * REGRESSION_RATIO).ceil() as u64
}

fn bench_camera() -> pcbcraft_ui_egui::board3d::BenchBasis {
    pcbcraft_ui_egui::board3d::BenchBasis::isometric([100.0, 100.0, 0.0], 280.0)
}

fn centred_default_board_camera() -> pcbcraft_ui_egui::board3d::BenchBasis {
    pcbcraft_ui_egui::board3d::BenchBasis::isometric([30.0, 20.0, 0.0], 280.0)
}
