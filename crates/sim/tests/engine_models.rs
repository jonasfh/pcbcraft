//! Model files written by us in the style part makers publish, read by the engine's netlist
//! reader. Two use dialect forms it refuses; their rewritten forms are what a translator
//! must produce (#1130).

use dune_core::{Circuit, Options};
use dune_netlist::deck::IncludeLoader;
use std::path::Path;

const DIODE: &str = include_str!("fixtures/models/diode.lib");
const DIODE_USE: &str = "V1 in 0 5\nR1 in a 1k\nD1 a 0 DXT4148\n";
const BJT: &str = include_str!("fixtures/models/bjt.lib");
const MOSFET: &str = include_str!("fixtures/models/mosfet.lib");
const OPAMP: &str = include_str!("fixtures/models/opamp.lib");
const OPAMP_PLAIN: &str = include_str!("fixtures/models/opamp_plain.lib");
const OPAMP_USE: &str = "VP p 0 12\nVN n 0 -12\nVIN in 0 0.1\nX1 in fb p n out OPXT358\nRF out fb 9k\nRG fb 0 1k\nRL out 0 10k\n";
const REGULATOR: &str = include_str!("fixtures/models/regulator.lib");
const REGULATOR_PLAIN: &str = include_str!("fixtures/models/regulator_plain.lib");
const REGULATOR_USE: &str = "V1 in 0 9\nV2 low 0 6\nX1 in 0 out VRXT7805\nR1 out 0 100\nX2 low 0 sag VRXT7805\nR2 sag 0 100\n";

/// Include files held in memory, as a file provider would hand them over.
struct Memory<'a>(&'a str, &'a str);

impl IncludeLoader for Memory<'_> {
    fn load(&mut self, path: &Path, _limit: u64) -> Result<String, String> {
        if path.file_name().is_some_and(|n| n == self.0) {
            Ok(self.1.to_string())
        } else {
            Err(format!("no file {}", path.display()))
        }
    }
}

fn load(deck: &str, files: &mut Memory) -> Result<Circuit, String> {
    let parsed = dune_netlist::parse_with_loader(Path::new("deck.cir"), deck.to_string(), files);
    if !parsed.is_clean() {
        return Err(format!("{:?}", parsed.diags));
    }
    let (circuit, _) = Circuit::from_netlist(&parsed.netlist).map_err(|e| e.to_string())?;
    Ok(circuit)
}

/// The operating point of `body`, as a lookup of net voltages.
fn solve(body: &str) -> Result<impl Fn(&str) -> Result<f64, String> + use<>, String> {
    let deck = format!("models\n{body}\n.end\n");
    let solved = load(&deck, &mut Memory("", ""))?
        .op(&Options::default())
        .map_err(|e| e.to_string())?;
    Ok(move |net: &str| {
        solved
            .solution
            .column(&format!("v({net})"))
            .and_then(|c| c.first().copied())
            .ok_or_else(|| format!("no net {net}"))
    })
}

fn between(what: &str, got: f64, low: f64, high: f64) -> Result<(), String> {
    if got >= low && got <= high {
        Ok(())
    } else {
        Err(format!("{what} is {got}, wanted {low} to {high}"))
    }
}

#[test]
fn diode_model_matches_the_diode_equation() -> Result<(), String> {
    let v = solve(&format!("{DIODE}\n{DIODE_USE}"))?("a")?;
    // Shockley with series resistance at 27 C.
    let amps = (5.0 - v) / 1000.0;
    let by_hand = 1.906 * 0.025_864_9 * (amps / 4.35e-9 + 1.0).ln() + amps * 0.6458;
    between("forward voltage", v, by_hand - 2e-3, by_hand + 2e-3)
}

#[test]
fn transistor_model_and_subcircuit_bias() -> Result<(), String> {
    let v = solve(&format!(
        "{BJT}\nV1 vcc 0 10\nRB vcc b 1MEG\nRC vcc c 1k\nQ1 c b 0 QXT3904"
    ))?;
    between("base", v("b")?, 0.55, 0.75)?;
    between("collector", v("c")?, 4.0, 9.0)?;
    let v = solve(&format!(
        "{MOSFET}\nV1 vcc 0 5\nVG g 0 5\nVOFF goff 0 0\nR1 vcc d 100\nR2 vcc doff 100\nX1 d g 0 MXT7000\nX2 doff goff 0 MXT7000"
    ))?;
    between("on drain", v("d")?, 0.0, 1.5)?;
    between("off drain", v("doff")?, 4.99, 5.001)
}

/// Gain ten of 0.1 V.
#[test]
fn rewritten_op_amp_has_its_gain() -> Result<(), String> {
    let v = solve(&format!("{OPAMP_PLAIN}\n{OPAMP_USE}"))?;
    between("out", v("out")?, 0.99, 1.01)
}

#[test]
fn rewritten_regulator_regulates_and_drops_out() -> Result<(), String> {
    let v = solve(&format!("{REGULATOR_PLAIN}\n{REGULATOR_USE}"))?;
    between("out", v("out")?, 4.95, 5.01)?;
    between("sag", v("sag")?, 3.95, 4.01)
}

/// When translation lands these two load and this test changes with it.
#[test]
fn dialect_forms_are_refused_and_never_dropped() -> Result<(), String> {
    for (form, body) in [
        ("POLY", format!("{OPAMP}\n{OPAMP_USE}")),
        ("VALUE=", format!("{REGULATOR}\n{REGULATOR_USE}")),
    ] {
        if solve(&body).is_ok() {
            return Err(format!("{form} loaded; check what was read"));
        }
    }
    Ok(())
}

/// Minimal cards: on pulls the drain down, off leaves it at the rail.
#[test]
fn modern_transistor_levels_switch() -> Result<(), String> {
    for (level, version) in [(8, "3.3.0"), (14, "4.8.3")] {
        let v = solve(&format!(
            "V1 vcc 0 1.8\nVG g 0 1.8\nR1 vcc d 10k\nR2 vcc off 10k\nM1 d g 0 0 NM W=10u L=0.2u\nM2 off 0 0 0 NM W=10u L=0.2u\n.model NM NMOS(LEVEL={level} VERSION={version} VTH0=0.5)"
        ))?;
        between("on", v("d")?, -0.01, 0.5)?;
        between("off", v("off")?, 1.7, 1.81)?;
    }
    Ok(())
}

#[test]
fn an_include_is_read_from_memory() -> Result<(), String> {
    let deck = format!("inc\n.include diode.lib\n{DIODE_USE}.end\n");
    load(&deck, &mut Memory("diode.lib", DIODE)).map(|_| ())
}
