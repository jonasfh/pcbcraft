//! Page storage bridge for the browser datasheet cache.

use pcbcraft_datasheet::browser_cache::{self, StringStore};
use std::cell::RefCell;
use std::collections::BTreeMap;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static TEST_PAGE_STORE: RefCell<Option<BTreeMap<String, String>>> = const { RefCell::new(None) };
}

struct ActiveStore;

#[cfg(target_arch = "wasm32")]
fn with_wasm_store<T>(f: impl FnOnce(&web_sys::Storage) -> Result<T, String>) -> Result<T, String> {
    let storage = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .ok_or_else(|| "Page storage is unavailable.".to_string())?;
    f(&storage)
}

/// Contract: crates/datasheet/src/browser_cache.rs
impl StringStore for ActiveStore {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        #[cfg(target_arch = "wasm32")]
        {
            with_wasm_store(|storage| {
                storage
                    .get_item(key)
                    .map_err(|_| "Page storage would not read a value.".into())
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            TEST_PAGE_STORE.with(|slot| {
                let guard = slot.borrow();
                Ok(guard.as_ref().and_then(|map| map.get(key).cloned()))
            })
        }
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            with_wasm_store(|storage| {
                storage
                    .set_item(key, value)
                    .map_err(|_| "Page storage would not keep a value.".into())
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            TEST_PAGE_STORE.with(|slot| {
                let mut guard = slot.borrow_mut();
                if let Some(map) = guard.as_mut() {
                    map.insert(key.to_owned(), value.to_owned());
                }
                Ok(())
            })
        }
    }

    fn remove(&mut self, key: &str) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            with_wasm_store(|storage| {
                storage
                    .remove_item(key)
                    .map_err(|_| "Page storage would not remove a value.".into())
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            TEST_PAGE_STORE.with(|slot| {
                if let Some(map) = slot.borrow_mut().as_mut() {
                    map.remove(key);
                }
                Ok(())
            })
        }
    }
}

/// Replace page storage for headless browser stories.
#[cfg(test)]
pub(crate) fn use_test_page_store(map: BTreeMap<String, String>) {
    TEST_PAGE_STORE.with(|slot| *slot.borrow_mut() = Some(map));
}

/// Clear the test page storage hook after a story.
#[cfg(test)]
pub(crate) fn clear_test_page_store() {
    TEST_PAGE_STORE.with(|slot| *slot.borrow_mut() = None);
}

fn now_rfc3339() -> String {
    "1970-01-01T00:00:00Z".into()
}

/// Cache PDF bytes when the browser build accepts them.
pub(crate) fn store_pdf(bytes: Vec<u8>, source_url: Option<&str>) -> Result<(), String> {
    let mut store = ActiveStore;
    let url = source_url.map(str::to_owned);
    browser_cache::store_pdf(&mut store, bytes, url, &now_rfc3339())?;
    Ok(())
}

/// Load a cached PDF for a part's web datasheet link.
pub(crate) fn load_by_url(url: &str) -> Result<Option<Vec<u8>>, String> {
    let mut store = ActiveStore;
    browser_cache::load_by_url(&mut store, url, &now_rfc3339())
}
