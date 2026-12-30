---
type: fix
area: io
issues: [2202]
user_visible: false
docs: [crates/io/src/spice_netlist.rs, crates/sim/src/source.rs, crates/sim/src/value.rs]
summary: Exported SPICE pulse cards use explicit rise, fall and period instead of zero.
---