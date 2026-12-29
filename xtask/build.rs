//! Rebuild xtask when the English catalog or text scan helpers change.
fn main() {
    println!("cargo:rerun-if-changed=../crates/text/strings/en.json");
    println!("cargo:rerun-if-changed=../crates/text/src/lib.rs");
}
