//! Acceptance checks for the research datasheet harvest (#114).
//!
//! # Dependencies
//! - crates/library/src/research_harvest.rs
//! - research/sources/library/
//!
//! # Do not
//! - Download manufacturer PDFs inside tests.

use std::path::Path;

use pcbcraft_library::verify_research_library_harvest;

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_harvest_lists_every_stored_pdf_in_the_manifest() -> Result<(), String> {
    let summary = verify_research_library_harvest(&repo_root())?;
    if summary.stored_pdfs < 35 {
        return Err(format!(
            "expected about forty stored datasheets, counted {}",
            summary.stored_pdfs
        ));
    }
    Ok(())
}

#[test]
fn each_part_toml_points_at_its_pdf_with_page_citations() -> Result<(), String> {
    let summary = verify_research_library_harvest(&repo_root())?;
    if summary.part_tomls != summary.stored_pdfs {
        return Err(format!(
            "part TOMLs ({}) must match stored PDFs ({})",
            summary.part_tomls, summary.stored_pdfs
        ));
    }
    Ok(())
}

#[test]
fn gaps_record_parts_the_harvest_could_not_download() -> Result<(), String> {
    let summary = verify_research_library_harvest(&repo_root())?;
    if summary.gaps == 0 {
        return Err("expected a non-empty gaps list for blocked manufacturer hosts".into());
    }
    Ok(())
}