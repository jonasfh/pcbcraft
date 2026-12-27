//! Refuse part files that cannot cite a datasheet source.
use super::parse::BuiltinPartDocument;

/// Check provenance and package records before generation.
pub fn validate_builtin_part(doc: &BuiltinPartDocument) -> Result<(), String> {
    if doc.datasheet.url.trim().is_empty() {
        return Err("a builtin part needs a datasheet url".into());
    }
    if doc.part.mpn.trim().is_empty() {
        return Err("a builtin part needs an MPN".into());
    }
    if doc.package.is_empty() {
        return Err("a builtin part needs at least one package".into());
    }
    for pkg in &doc.package {
        if pkg.id.trim().is_empty() {
            return Err("a package needs an id".into());
        }
        if pkg.pin.is_empty() {
            return Err(format!("package {} has no pins", pkg.id));
        }
        if pkg.pin.len() != pkg.pin_count as usize {
            return Err(format!(
                "package {} lists {} pins but pin_count is {}",
                pkg.id,
                pkg.pin.len(),
                pkg.pin_count
            ));
        }
        let mut numbers = std::collections::BTreeSet::new();
        for pin in &pkg.pin {
            if pin.number.trim().is_empty() {
                return Err(format!("package {} has a pin without a number", pkg.id));
            }
            if !numbers.insert(pin.number.clone()) {
                return Err(format!(
                    "package {} repeats pin number {}",
                    pkg.id, pin.number
                ));
            }
        }
    }
    Ok(())
}
