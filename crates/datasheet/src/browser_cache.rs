//! Browser datasheet cache: index plus bytes in page storage.

use crate::gate;
use crate::ingest_pdf;
use crate::record::CacheRecord;
use base64::Engine as _;
use serde::{Deserialize, Serialize};

/// Key for the JSON list of [`CacheRecord`] rows.
pub const INDEX_KEY: &str = "pcbcraft.datasheet.index";

/// Default cap on cached PDF bytes in page storage.
pub const CACHE_CAP_BYTES: u64 = gate::BROWSER_PAGE_STORAGE_CAP_BYTES;

/// Read and write UTF-8 strings in page storage.
pub trait StringStore {
    /// Read a value or report why the read failed.
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    /// Store a value or report why the write failed.
    fn set(&mut self, key: &str, value: &str) -> Result<(), String>;
    /// Remove a value or report why the remove failed.
    fn remove(&mut self, key: &str) -> Result<(), String>;
}

/// Storage key for the PDF bytes of one digest.
pub fn bytes_key(sha256: &str) -> String {
    format!("pcbcraft.datasheet.bytes.{sha256}")
}

#[derive(Debug, Deserialize, Serialize)]
struct IndexDoc {
    records: Vec<CacheRecord>,
}

fn read_index(store: &dyn StringStore) -> Result<Vec<CacheRecord>, String> {
    let Some(text) = store.get(INDEX_KEY)? else {
        return Ok(Vec::new());
    };
    let doc: IndexDoc = serde_json::from_str(&text)
        .map_err(|_| "The datasheet index in page storage is damaged.".to_string())?;
    Ok(doc.records)
}

fn write_index(store: &mut dyn StringStore, records: &[CacheRecord]) -> Result<(), String> {
    let text = serde_json::to_string(&IndexDoc {
        records: records.to_vec(),
    })
    .map_err(|e| format!("Could not encode the datasheet index: {e}"))?;
    store.set(INDEX_KEY, &text)
}

fn encode_bytes(bytes: &[u8]) -> Result<String, String> {
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn decode_bytes(text: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|_| "Cached datasheet bytes are not valid.".to_string())
}

fn storage_weight(raw_pdf_bytes: u64) -> u64 {
    raw_pdf_bytes.saturating_mul(4).div_ceil(3)
}

/// Drop least-recently-used records until encoded blobs fit the page storage cap.
fn evict_for_page_storage(records: &mut Vec<CacheRecord>, cap_bytes: u64) -> Vec<String> {
    let mut total: u64 = records.iter().map(|r| storage_weight(r.byte_len)).sum();
    if total <= cap_bytes {
        return Vec::new();
    }
    records.sort_by(|a, b| a.last_used_at.cmp(&b.last_used_at));
    let mut removed = Vec::new();
    while total > cap_bytes {
        let Some(oldest) = records.first() else {
            break;
        };
        total = total.saturating_sub(storage_weight(oldest.byte_len));
        removed.push(oldest.sha256.clone());
        records.remove(0);
    }
    removed
}

/// Store PDF bytes after validation, refresh the index and evict old entries.
pub fn store_pdf(
    store: &mut dyn StringStore,
    bytes: Vec<u8>,
    source_url: Option<String>,
    now: &str,
) -> Result<CacheRecord, String> {
    let url = source_url
        .as_deref()
        .and_then(gate::http_url)
        .map(|u| u.to_owned());
    let (mut record, bytes) = ingest_pdf(bytes, url, None, now)?;
    let key = record.sha256.clone();
    let encoded = encode_bytes(&bytes)?;

    let mut index = read_index(store)?;
    if let Some(row) = index.iter_mut().find(|r| r.sha256 == key) {
        if let Some(link) = record.source_url.clone() {
            row.source_url = Some(link);
        }
        row.touch(now);
        record = row.clone();
    } else {
        index.push(record.clone());
    }
    let dropped = evict_for_page_storage(&mut index, CACHE_CAP_BYTES);
    for digest in dropped {
        let _ = store.remove(&bytes_key(&digest));
    }
    if !index.iter().any(|r| r.sha256 == key) {
        return Ok(record);
    }
    store.set(&bytes_key(&key), &encoded)?;
    write_index(store, &index)?;
    Ok(record)
}

/// Read cached bytes for a web address when the index lists them.
pub fn load_by_url(
    store: &dyn StringStore,
    raw_url: &str,
    now: &str,
) -> Result<Option<Vec<u8>>, String> {
    let Some(url) = gate::http_url(Some(raw_url)) else {
        return Ok(None);
    };
    let mut index = read_index(store)?;
    let Some(pos) = index
        .iter()
        .position(|r| r.source_url.as_deref() == Some(url.as_str()))
    else {
        return Ok(None);
    };
    index[pos].touch(now);
    let digest = index[pos].sha256.clone();
    write_index(store, &index)?;
    load_by_digest(store, &digest)
}

/// Read cached bytes by SHA-256 key when the blob is still present.
pub fn load_by_digest(store: &dyn StringStore, sha256: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(text) = store.get(&bytes_key(sha256))? else {
        return Ok(None);
    };
    decode_bytes(&text).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct MapStore(BTreeMap<String, String>);

    impl StringStore for MapStore {
        fn get(&self, key: &str) -> Result<Option<String>, String> {
            Ok(self.0.get(key).cloned())
        }
        fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
            self.0.insert(key.to_owned(), value.to_owned());
            Ok(())
        }
        fn remove(&mut self, key: &str) -> Result<(), String> {
            self.0.remove(key);
            Ok(())
        }
    }

    fn sample_pdf() -> Vec<u8> {
        crate::fixture_pdf::one_page_text()
    }

    #[test]
    fn a_cached_datasheet_loads_from_browser_storage() -> Result<(), String> {
        let mut store = MapStore(BTreeMap::new());
        let url = "https://example.com/part.pdf";
        let bytes = sample_pdf();
        store_pdf(
            &mut store,
            bytes.clone(),
            Some(url.to_owned()),
            "2026-01-01T00:00:00Z",
        )?;
        let loaded = load_by_url(&store, url, "2026-01-02T00:00:00Z")?
            .ok_or("cached bytes should be present")?;
        assert_eq!(loaded, bytes);
        Ok(())
    }
}
