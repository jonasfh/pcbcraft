---
type: feature
area: library
issues: [366]
user_visible: true
docs: n/a: browser behaviour is documented in existing web and library strings
summary: The web build opens dropped PDFs in the datasheet reader, caches attachments in page storage (about 3 MiB encoded blob budget, roughly 2.25 MiB raw PDF) with LRU eviction, lets the person clear a saved copy to reopen the maker link, allows the same PDF under multiple URLs, yields the cache on browser save when that frees room for design recovery or clears it when recovery alone cannot fit, rejects PDFs over the shared 25 MiB limit before parsing, and rolls back failed writes. Link-out opens in a new tab; drops attach only in the library reader while link-out is on screen after Hayro validation. The wasm page drop handler skips PDFs so egui drag-and-drop does not open them twice.
---