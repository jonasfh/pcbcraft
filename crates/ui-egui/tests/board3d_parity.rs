//! Serial versus parallel 3D picture parity (issue 367).

use pcbcraft_doc::Project;
use pcbcraft_io::{MeshLayers, bench_project_600_parts, board_mesh};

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
fn serial_and_parallel_match_when_a_flat_face_spans_the_picture_width() -> Result<(), String> {
    let mesh = wide_board_mesh_for_flat_top_parity()?;
    let basis = flat_top_face_fills_frame_camera();
    let w = 320usize;
    let h = 120usize;
    let serial = pcbcraft_ui_egui::board3d::bench_render_supersample(&mesh, &basis, w, h, 1, 1);
    let parallel = pcbcraft_ui_egui::board3d::bench_render_supersample(&mesh, &basis, w, h, 4, 1);
    if serial.pixels != parallel.pixels {
        return Err(
            "serial and parallel must match when a flat board face spans the frame width".into(),
        );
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

fn bench_camera() -> pcbcraft_ui_egui::board3d::BenchBasis {
    pcbcraft_ui_egui::board3d::BenchBasis::isometric([100.0, 100.0, 0.0], 280.0)
}

fn centred_default_board_camera() -> pcbcraft_ui_egui::board3d::BenchBasis {
    pcbcraft_ui_egui::board3d::BenchBasis::isometric([30.0, 20.0, 0.0], 280.0)
}

/// Large default project so the picture sits inside one flat mask triangle.
fn wide_board_mesh_for_flat_top_parity() -> Result<pcbcraft_io::BoardMesh, String> {
    let mut project = Project::default();
    project.board.width = 600.0;
    project.board.height = 600.0;
    board_mesh(&project, MeshLayers::default())
}

/// Top-down camera centred on the board so every row is one flat mask face (ss 1 moving path).
fn flat_top_face_fills_frame_camera() -> pcbcraft_ui_egui::board3d::BenchBasis {
    const PITCH: f64 = std::f64::consts::FRAC_PI_2 - 0.02;
    pcbcraft_ui_egui::board3d::BenchBasis::angled(0.0, PITCH, [300.0, 300.0, 0.0], 8.0)
}
