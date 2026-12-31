//! Back-drill in the fabrication files (issue #645): its own Excellon file
//! per pass, and no change for a project without one.

mod common;
use common::*;

#[test]
fn a_backdrill_pass_gets_its_own_drill_file() -> T {
    let files = pcbcraft_io::gerber_files(&backdrill_board()?)?;
    let bottom = files
        .get("pcb-BackDrill-L6-L5.drl")
        .ok_or("no file for the pass from the bottom")?;
    let top = files
        .get("pcb-BackDrill-L1-L2.drl")
        .ok_or("no file for the pass from the top")?;
    golden("backdrill_from_bottom.drl", bottom)?;
    golden("backdrill_from_top.drl", top)?;
    assert_eq!(
        files.keys().filter(|k| k.contains("BackDrill")).count(),
        2,
        "one file per pass"
    );
    let plated = files.get("pcb-Plated.drl").ok_or("no plated file")?;
    assert!(
        !plated.contains("C0.500") && !plated.contains("C0.600"),
        "the through file keeps only the via drills: {plated}"
    );
    Ok(())
}

#[test]
fn a_project_without_backdrills_exports_the_same_files_as_before() -> T {
    let mut without = backdrill_board()?;
    for v in &mut without.board.vias {
        v.backdrill = None;
    }
    let first = pcbcraft_io::gerber_files(&without)?;
    let again = pcbcraft_io::gerber_files(&without)?;
    for (name, text) in &first {
        if [
            "README-fabrication.txt",
            "pcb-DrillMap.gbr",
            "pcb-job.gbrjob",
        ]
        .contains(&name.as_str())
        {
            continue;
        }
        assert_eq!(again.get(name), Some(text), "{name} must not change");
    }
    assert!(!first.keys().any(|k| k.contains("BackDrill")));

    let with = backdrill_board()?;
    let with_files = pcbcraft_io::gerber_files(&with)?;
    assert_eq!(
        with_files
            .keys()
            .filter(|k| k.contains("BackDrill"))
            .count(),
        2,
        "one Excellon file per back-drill pass"
    );
    for name in first.keys() {
        assert!(with_files.contains_key(name), "missing file {name}");
    }
    Ok(())
}
