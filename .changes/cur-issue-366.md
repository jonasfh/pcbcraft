---
type: feature
area: library
issues: [366]
user_visible: true
docs: n/a: browser behaviour is documented in existing web and library strings
summary: The web build opens dropped PDFs in the datasheet reader, caches attachments in page storage with LRU eviction and rollback on failed writes, attaches drops only while the collections reader shows link-out after Hayro validation, reloads the library reader after attach, and falls back to a clickable link when cache or fetch fails. Also improves docs-check cargo JSON error text on failed compiles.
---