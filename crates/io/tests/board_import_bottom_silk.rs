//! Bottom-mount footprint silk survives import on the back legend.
use pcbcraft_doc::Layer;
use pcbcraft_io::{gerber_silk, read_board_interchange, read_board_interchange_report};
use pcbcraft_library::Graphic;

const BOTTOM_SILK: &str = include_str!("fixtures/board_import_bottom_silk.kicad_pcb");

fn silk_line_layer(project: &pcbcraft_doc::Project) -> Result<&str, String> {
    let c = project.components.first().ok_or("missing component")?;
    let lib = c.library_footprint.as_ref().ok_or("missing footprint")?;
    let layer = match lib.definition.graphics.first().ok_or("missing graphic")? {
        Graphic::Line { layer, .. } => layer.as_str(),
        other => return Err(format!("expected a line, got {other:?}")),
    };
    Ok(layer)
}

#[test]
fn imported_bottom_silk_is_top_authored_in_the_library() -> Result<(), String> {
    let project = read_board_interchange(BOTTOM_SILK)?;
    assert_eq!(silk_line_layer(&project)?, "F.SilkS");
    let fp = project
        .board
        .footprints
        .first()
        .ok_or("missing footprint")?;
    assert_eq!(fp.board_side(), Layer::Back);
    Ok(())
}

#[test]
fn imported_bottom_silk_stays_on_the_back_legend_at_the_board_position() -> Result<(), String> {
    let project = read_board_interchange(BOTTOM_SILK)?;
    let front = gerber_silk(&project, Layer::Front)?;
    let back = gerber_silk(&project, Layer::Back)?;
    assert!(
        !front.contains("X17000000Y16000000"),
        "front legend must not carry the imported bottom silk"
    );
    assert!(
        back.contains("X17000000Y14000000"),
        "the board-space start of the line stays on bottom silk: {back}"
    );
    Ok(())
}

#[test]
fn bottom_silk_round_trip_keeps_top_authored_graphics() -> Result<(), String> {
    let first = read_board_interchange(BOTTOM_SILK)?;
    let exported = pcbcraft_io::kicad_board(&first)?;
    let second = read_board_interchange(&exported)?;
    assert_eq!(silk_line_layer(&first)?, "F.SilkS");
    assert_eq!(silk_line_layer(&second)?, "F.SilkS");
    let first_line = first.components[0]
        .library_footprint
        .as_ref()
        .ok_or("footprint")?
        .definition
        .graphics[0]
        .clone();
    let second_line = second.components[0]
        .library_footprint
        .as_ref()
        .ok_or("footprint")?
        .definition
        .graphics[0]
        .clone();
    assert_eq!(
        first_line, second_line,
        "board export rewrote the library silk"
    );
    let _ = read_board_interchange_report(BOTTOM_SILK)?;
    Ok(())
}
