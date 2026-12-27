---
type: feature
area: library
issues: [366]
user_visible: true
docs: n/a: browser behaviour is documented in existing web and library strings
summary: The web build opens dropped PDFs in the datasheet reader, caches attachments in page storage with LRU eviction weighted per blob, allows the same PDF under multiple URLs, clears orphaned blobs when the index is reset, and rolls back failed writes. Drops attach only while the collections reader shows link-out after Hayro validation.
---