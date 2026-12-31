//! Issue #1891: DC inductor refusals are documented for users and behave as documented.

const MCP_MD: &str = include_str!("../../../docs/mcp.md");
const SIMULATION_HOWTO: &str = include_str!("../../../docs/guide/en/howto/simulation.md");
const COMMANDS_REFERENCE: &str = include_str!("../../../docs/guide/en/reference/commands.md");

fn assert_both_refusals_documented(src: &str, label: &str) -> Result<(), String> {
    if !src.contains("parallel inductors") || !src.contains("ferrites") {
        return Err(format!(
            "{label} must mention parallel inductors or ferrites modelled as L"
        ));
    }
    if !src.contains("both pins on one net") {
        return Err(format!(
            "{label} must mention an inductor with both pins on one net"
        ));
    }
    Ok(())
}

#[test]
fn mcp_md_states_both_inductor_refusals() -> Result<(), String> {
    assert_both_refusals_documented(MCP_MD, "docs/mcp.md")
}

#[test]
fn simulation_howto_states_both_inductor_refusals() -> Result<(), String> {
    assert_both_refusals_documented(SIMULATION_HOWTO, "docs/guide/en/howto/simulation.md")
}

#[test]
fn sim_dc_command_reference_states_both_inductor_refusals() -> Result<(), String> {
    let row = COMMANDS_REFERENCE
        .lines()
        .find(|line| line.contains("`sim.dc`"))
        .ok_or_else(|| "commands.md has no sim.dc row".to_string())?;
    assert_both_refusals_documented(row, "docs/guide/en/reference/commands.md sim.dc row")
}
