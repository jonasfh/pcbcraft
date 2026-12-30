---
type: fix
area: schematic
issues: [2075]
user_visible: true
docs: n/a: drag preview cache is an internal ui-egui performance fix only
summary: Multi-select drags reuse which objects preview accepts when every member still moves together, instead of retesting every pointer move.
---