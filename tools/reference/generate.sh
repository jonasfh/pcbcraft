#!/usr/bin/env bash
# Regenerate crates/sim/tests/fixtures/independent/*/golden.txt using a local
# reference circuit simulator (release 47). Never run from CI or from the app.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
fixtures="$root/crates/sim/tests/fixtures/independent"
models="$root/crates/sim/tests/fixtures/models"

if ! command -v ngspice >/dev/null 2>&1; then
  echo "ngspice is required on the host" >&2
  exit 1
fi

exec python3 - "$fixtures" "$models" <<'PY'
import hashlib
import re
import subprocess
import sys
from pathlib import Path

fixtures = Path(sys.argv[1])
models = Path(sys.argv[2])
TIGHT = ".options reltol=1e-6 vntol=1e-9 abstol=1e-15 chgtol=1e-17"
DEFAULT = ".options reltol=0.001 vntol=1e-6 abstol=1e-12 chgtol=1e-14"
NAME = "reference circuit simulator"


def body(case: str) -> str:
    text = (fixtures / case / "deck.cir").read_text()
    lines = []
    for ln in text.splitlines():
        if ln.strip().lower().startswith(".end"):
            continue
        match = re.match(r"\s*\.include\s+(\S+)", ln, re.I)
        if match:
            name = match.group(1).strip('"')
            lines.append(f".include {models / name}")
        else:
            lines.append(ln)
    return "\n".join(lines) + "\n"


CASES_OP = {
    "diode": ["a"],
    "bjt": ["b", "c"],
    "mos3": ["d", "doff"],
    "mos8": ["d", "off"],
    "mos14": ["d", "off"],
    "opamp": ["out"],
    "regulator": ["out", "sag"],
}
CASES_TRAN = {
    "rc": ("v2", "2", "1m", "10u", "5m", 5.0, "linear"),
    "rlc": ("v3", "3", "1m", "1u", "2.1m", 1.0, "linear"),
    "lc": ("v2", "2", "1m", "1u", "2m", 1.0, "linear"),
    "rectifier": ("vout", "out", "4.5m", "2u", "5m", 5.0, "nonlinear"),
    "common_emitter": ("vc", "c", "4m", "2u", "4m", 1.0, "nonlinear"),
}

def run(case: str, deck: str) -> str:
    path = Path(f"/tmp/golden_{case}.cir")
    path.write_text(deck)
    return subprocess.run(
        ["ngspice", "-b", str(path)],
        cwd=fixtures / case,
        capture_output=True,
        text=True,
    ).stdout

def parse_op(out: str, ncol: int):
    tables = list(re.finditer(r"Index\s+([^\n]+)\n-+\n((?:\d+\t[^\n]+\n)+)", out))
    row = tables[-1].group(2).strip().split("\n")[0].split("\t")[1 : 1 + ncol]
    return [float(x) for x in row]

def parse_measure(out: str, name: str) -> float:
    m = re.search(rf"^{re.escape(name)}\s+=\s+([\d.eE+\-]+)", out, re.M)
    if not m:
        raise RuntimeError(out[-500:])
    return float(m.group(1))

def write(case: str, lines: list[str]) -> None:
    body_text = "\n".join(lines) + "\n"
    num_hash = hashlib.sha256(body_text.encode()).hexdigest()
    deck_hash = hashlib.sha256((fixtures / case / "deck.cir").read_bytes()).hexdigest()
    header = [
        f"simulator_name={NAME}",
        "simulator_release=47",
        "command=reference simulator batch deck with tight and default option blocks",
        f"deck_sha256={deck_hash}",
        f"numbers_sha256={num_hash}",
    ]
    (fixtures / case / "golden.txt").write_text("\n".join(header + lines) + "\n")

for case, nodes in CASES_OP.items():
    def op(opts: str):
        prints = " ".join(f"v({n})" for n in nodes)
        deck = opts + "\n" + body(case) + f".op\n.print op {prints}\n.end\n"
        vals = parse_op(run(case, deck), len(nodes))
        return dict(zip(nodes, vals))

    tight, loose = op(TIGHT), op(DEFAULT)
    lines = ["kind=op", "tight_reltol=1e-6"]
    for n in nodes:
        sp = max(abs(tight[n] - loose[n]), 1e-15)
        lines += [f"node.{n}={tight[n]:.17g}", f"spread.{n}={sp:.17g}"]
    write(case, lines)

for case, (mname, node, at, step, end, swing, kind) in CASES_TRAN.items():
    def tran(opts: str) -> float:
        deck = (
            opts
            + "\n"
            + body(case)
            + f".tran {step} {end}\n.measure tran {mname} FIND v({node}) AT={at}\n.end\n"
        )
        return parse_measure(run(case, deck), mname)

    tight, loose = tran(TIGHT), tran(DEFAULT)
    sp = max(abs(tight - loose), 1e-15)
    lines = [
        "kind=tran",
        "tight_reltol=1e-6",
        f"tran.node={node}",
        f"tran.time_at={at}",
        f"tran.step={step}",
        f"tran.end={end}",
        f"tran.swing={swing:.17g}",
        f"tran.curve={kind}",
        f"value={tight:.17g}",
        f"spread={sp:.17g}",
    ]
    write(case, lines)
    print(case, tight)
PY