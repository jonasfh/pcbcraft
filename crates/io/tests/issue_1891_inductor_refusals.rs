//! Issue #1891: DC inductor refusals are written in the module headers and behave as documented.

const SCHEMATIC_SIM: &str = include_str!("../src/schematic_sim.rs");
const SIM_DC: &str = include_str!("../../engine/src/sim.rs");

fn rules_section<'a>(src: &'a str, label: &'a str) -> Result<&'a str, String> {
    let start = src
        .find("# Rules")
        .ok_or_else(|| format!("{label} has no Rules section"))?;
    let rest = &src[start..];
    let end = rest.find("\n//!\n//! # ").unwrap_or(rest.len());
    Ok(&rest[..end])
}

fn assert_both_refusals_documented(src: &str, label: &str) -> Result<(), String> {
    let rules = rules_section(src, label)?;
    if !rules.contains("parallel inductors") || !rules.contains("ferrites") {
        return Err(format!(
            "{label} rules must mention parallel inductors or ferrites modelled as L"
        ));
    }
    if !rules.contains("both pins on one net") {
        return Err(format!(
            "{label} rules must mention an inductor with both pins on one net"
        ));
    }
    Ok(())
}

#[test]
fn schematic_sim_module_header_states_both_inductor_refusals() -> Result<(), String> {
    assert_both_refusals_documented(SCHEMATIC_SIM, "schematic_sim.rs")
}

#[test]
fn sim_dc_user_module_states_both_inductor_refusals() -> Result<(), String> {
    assert_both_refusals_documented(SIM_DC, "engine sim.rs")
}
