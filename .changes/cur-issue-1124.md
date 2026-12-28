---
type: fix
area: engine
issues: [1124]
user_visible: true
docs: [docs/mcp.md, crates/engine/src/sim.rs, crates/io/src/schematic_sim.rs]
summary: A direct current solve now treats inductors as shorts in the netlist and the export.
---