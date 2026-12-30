---
type: fix
area: schematic
issues: [2075]
user_visible: true
docs: n/a: drag preview cache is an internal ui-egui performance fix only
summary: Multi-select drags reuse which objects preview accepts and retest only refused members at each new delta, instead of running the full preview loop on every pointer move.
---