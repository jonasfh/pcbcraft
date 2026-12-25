//! Acceptance tests for issue #368 (spike harness and report).
//!
//! Context: the full 50-part corpus is downloaded at measure time and never committed. These tests
//! use generated PDF fixtures and checked-in sample JSONL so CI proves the harness shape and fail
//! rule without the network.
//!
//! Dependencies: `src/report.rs`, `src/bin/spike.rs`, `corpus-manifest.tsv`, `trait_sketch.rs`.
//!
//! Do not: download datasheets inside tests.

use std::process::Command;
use std::sync::OnceLock;

use datasheet_spike::fixtures;
use datasheet_spike::report::{self, WasmBuild};

fn spike_bin() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        std::env::var("CARGO_BIN_EXE_spike").unwrap_or_else(|_| {
            let out = Command::new("cargo")
                .args(["build", "--quiet", "--bin", "spike"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .output()
                .expect("build spike");
            assert!(out.status.success(), "spike build failed");
            format!("{}/target/debug/spike", env!("CARGO_MANIFEST_DIR"))
        })
    })
}

fn read_fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

#[test]
fn a_newcomer_runs_the_corpus_harness() {
    let dir = std::env::temp_dir().join("datasheet-spike-harness");
    let _ = std::fs::create_dir_all(&dir);
    let pdf = dir.join("one.pdf");
    let all = fixtures::all();
    let f = all.first().expect("fixture");
    std::fs::write(&pdf, &f.bytes).expect("write pdf");
    let out = Command::new(spike_bin())
        .args([
            "bench",
            pdf.to_str().expect("path"),
            "--pages",
            "1",
            "--tag",
            "fixture",
        ])
        .output()
        .expect("run bench");
    assert!(out.status.success(), "bench: {}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"kind\":\"page\""), "expected page json");
    assert!(text.contains("\"kind\":\"doc\""), "expected doc json");
}

#[test]
fn a_newcomer_sees_render_time_metrics() {
    let sample = read_fixture("sample_results.jsonl");
    let (pages, _) = report::parse_lines(&sample).expect("parse");
    assert!(pages.iter().any(|p| p.render_ms > 0.0));
}

#[test]
fn a_newcomer_sees_memory_metrics() {
    let sample = read_fixture("sample_results.jsonl");
    let (_, docs) = report::parse_lines(&sample).expect("parse");
    assert!(
        docs.iter().any(|d| d.peak_rss_kb.unwrap_or(0) > 0),
        "doc lines should carry peak_rss_kb"
    );
}

#[test]
fn a_newcomer_sees_wasm_build_results() {
    let wasm: WasmBuild =
        serde_json::from_str(&read_fixture("wasm-build.json")).expect("wasm json");
    assert!(wasm.hayro_ok);
    assert!(wasm.hayro_wasm_kb > 0);
}

#[test]
fn a_newcomer_sees_wrong_page_counts() {
    let sample = read_fixture("sample_results.jsonl");
    let (pages, _) = report::parse_lines(&sample).expect("parse");
    let summary = report::summarise_hayro(&pages, &[]);
    assert_eq!(summary.pages, 3);
    assert_eq!(summary.wrong_pages, 1);
    assert!(report::wrong_fraction(&summary) > 0.03);
}

#[test]
fn a_newcomer_sees_glyph_box_accuracy() {
    let sample = read_fixture("sample_results.jsonl");
    let (pages, docs) = report::parse_lines(&sample).expect("parse");
    let summary = report::summarise_hayro(&pages, &docs);
    assert!(summary.glyph_word_pct > 90.0);
}

#[test]
fn a_newcomer_sees_pin_table_hit_rate() {
    let sample = read_fixture("sample_results.jsonl");
    let (pages, docs) = report::parse_lines(&sample).expect("parse");
    let summary = report::summarise_hayro(&pages, &docs);
    assert!(summary.pin_hit_pct > 80.0);
}

#[test]
fn a_newcomer_sees_the_results_table_on_parent_issue() {
    let sample = read_fixture("sample_results.jsonl");
    let (pages, docs) = report::parse_lines(&sample).expect("parse");
    let hayro = report::summarise_hayro(&pages, &docs);
    let wasm: WasmBuild =
        serde_json::from_str(&read_fixture("wasm-build.json")).expect("wasm json");
    let table = report::markdown_table(&hayro, &wasm, report::recommend_hayro_desktop(&hayro));
    assert!(table.contains("| Metric |"));
    assert!(table.contains("Recommendation:"));
    assert!(
        table.contains("reference rasteriser"),
        "sample fixture should trip the fail rule"
    );
}

#[test]
fn a_newcomer_sees_the_trait_sketch_attached() {
    let sketch = std::fs::read_to_string(format!(
        "{}/trait_sketch.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("trait sketch");
    assert!(sketch.contains("trait PageRenderer"));
    assert!(sketch.contains("trait TextLayer"));
}

#[test]
fn corpus_manifest_lists_about_fifty_parts() {
    let manifest = std::fs::read_to_string(format!(
        "{}/corpus-manifest.tsv",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("manifest");
    let rows = manifest.lines().skip(1).filter(|l| !l.trim().is_empty()).count();
    assert!(rows >= 50, "expected at least 50 corpus rows, got {rows}");
}