---
type: feature
area: library
issues: [366]
user_visible: true
docs: n/a: browser behaviour is documented in existing web and library strings
summary: The web build opens dropped PDFs in the datasheet reader, caches attachments in page storage with LRU eviction that frees space before writes, attaches drops only during link-out, reloads the library reader after attach, and shows a clickable link when a remote fetch is blocked. Also improves docs-check cargo JSON error text on failed compiles.
---