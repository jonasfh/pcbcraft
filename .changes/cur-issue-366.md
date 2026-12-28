---
type: feature
area: library
issues: [366]
user_visible: true
docs: docs/library-tab.md
summary: The web build opens dropped PDFs in the datasheet reader pane without caching them; page storage holds only PDFs attached to a blocked http(s) link (about 3 MiB encoded blob budget, roughly 2.25 MiB raw PDF) with LRU eviction, clear saved copy to reopen the maker link, duplicate digests under multiple URLs, recovery yield on browser save that LRU-evicts then clears the datasheet cache when recovery can share the budget estimate with cache slack and still needs room beside the cache (large recovery below the budget cap clears attached PDFs so the design can save; attached PDFs stay when recovery alone meets or exceeds the shared budget estimate), attach refused when design recovery plus the new encoded PDF and slack would not survive the next save (same shared budget rule as yield), rejection of PDFs over the shared 25 MiB limit before parsing on web open paths, and rollback on failed writes. Http(s) sources use link-out even when the URL fails cache gates (whitespace or length); gate rules apply only to storage. Link-out opens in a new tab; drops attach only in the library reader while link-out is on screen after Hayro validation. The wasm page drop handler skips PDFs so egui drag-and-drop does not open them twice.
---