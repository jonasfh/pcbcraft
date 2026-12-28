//! 3D software renderer benchmark for large boards (issue 367).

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
) -> Result<u64, String> {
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
    Ok(elapsed)
}

#[test]
fn six_hundred_parts_render_stays_within_the_baseline() -> Result<(), String> {
    let mesh = six_hundred_part_mesh()?;
    let basis = bench_camera();
    let single_ms = assert_render_within_baseline(&mesh, &basis, 1, "single-threaded 3D render")?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let start = pcbcraft_clock::instant_now();
        let _ = pcbcraft_ui_egui::board3d::bench_render(&mesh, &basis, 800, 600, 0);
        let default_ms = start.elapsed().as_millis() as u64;
        println!(
            "default-thread 3D render: {default_ms} ms (single-thread was {single_ms} ms; compare on one release host against main)"
        );
    }
    Ok(())
}

fn regression_limit_ms() -> u64 {
    ((BASELINE_MS as f64) * REGRESSION_RATIO).ceil() as u64
}

fn bench_camera() -> pcbcraft_ui_egui::board3d::BenchBasis {
    pcbcraft_ui_egui::board3d::BenchBasis::isometric([100.0, 100.0, 0.0], 280.0)
}
