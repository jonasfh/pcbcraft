#![cfg(not(target_arch = "wasm32"))]

use pcbcraft_library::credentials::{self, KeyStore, MemoryKeyStore};
use pcbcraft_library::http_client::{
    HttpClient, HttpError, HttpRequest, HttpResponse, RecordedHttp,
};
use pcbcraft_library::mouser::MouserSource;
use pcbcraft_library::sources::PartSource;
use std::sync::{Arc, Mutex};

const SEARCH: &str = include_str!("fixtures/sources/mouser_search.json");

fn source_err(
    e: pcbcraft_library::credentials::CredentialError,
) -> pcbcraft_library::sources::SourceError {
    pcbcraft_library::sources::SourceError::Unavailable(e.to_string())
}

fn search_recorded(
    body: &str,
    query: &str,
) -> Result<Vec<pcbcraft_library::sources::PartResult>, pcbcraft_library::sources::SourceError> {
    let store = Arc::new(MemoryKeyStore::default());
    store
        .set(credentials::keys::MOUSER_API_KEY, "sample-key")
        .map_err(source_err)?;
    let url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=sample-key";
    let http = Arc::new(RecordedHttp::new(vec![(
        HttpRequest {
            method: "POST".into(),
            url: url.into(),
            headers: Default::default(),
            body: Vec::new(),
        },
        HttpResponse {
            status: 200,
            headers: Default::default(),
            body: body.as_bytes().to_vec(),
        },
    )]));
    MouserSource::new(http, store).search(query)
}

#[test]
fn mouser_search_parses_a_recorded_response() -> Result<(), pcbcraft_library::sources::SourceError>
{
    let store = Arc::new(MemoryKeyStore::default());
    store
        .set(credentials::keys::MOUSER_API_KEY, "sample-key")
        .map_err(source_err)?;
    let url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=sample-key";
    let http = Arc::new(RecordedHttp::new(vec![(
        HttpRequest {
            method: "POST".into(),
            url: url.into(),
            headers: Default::default(),
            body: Vec::new(),
        },
        HttpResponse {
            status: 200,
            headers: Default::default(),
            body: SEARCH.as_bytes().to_vec(),
        },
    )]));
    let source = MouserSource::new(http, store);
    let found = source.search("CRCW060310K0FKEA")?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].mpn, "CRCW060310K0FKEA");
    assert!(found[0].stock > 0);
    assert!(!found[0].price_breaks.is_empty());
    Ok(())
}

#[test]
fn a_rejected_mouser_key_gives_a_plain_message()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let store = Arc::new(MemoryKeyStore::default());
    store
        .set(credentials::keys::MOUSER_API_KEY, "wrong-key")
        .map_err(source_err)?;
    let url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=wrong-key";
    let http = Arc::new(RecordedHttp::new(vec![(
        HttpRequest {
            method: "POST".into(),
            url: url.into(),
            headers: Default::default(),
            body: Vec::new(),
        },
        HttpResponse {
            status: 200,
            headers: Default::default(),
            body: br#"{"Errors":[{"Id":0,"Code":"Invalid","Message":"Invalid unique identifier.","ResourceKey":"InvalidIdentifier"}],"SearchResults":null}"#.to_vec(),
        },
    )]));
    let refused = MouserSource::new(http, store).search("R1");
    assert_eq!(
        refused,
        Err(pcbcraft_library::sources::SourceError::Unavailable(
            pcbcraft_library::source_errors::UNAPPROVED_KEY_MESSAGE.into()
        ))
    );
    Ok(())
}

/// Keeps every request and answers with the recorded search.
#[derive(Default)]
struct Capture(Mutex<Vec<HttpRequest>>);

/// Contract: crates/platform/src/http.rs
impl HttpClient for Capture {
    fn call(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        self.0
            .lock()
            .map_err(|_| HttpError::Failed("lock".into()))?
            .push(request.clone());
        Ok(HttpResponse {
            status: 200,
            headers: Default::default(),
            body: SEARCH.as_bytes().to_vec(),
        })
    }
}

#[test]
fn a_part_search_posts_the_documented_json_body()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let store = Arc::new(MemoryKeyStore::default());
    store
        .set(credentials::keys::MOUSER_API_KEY, "sample-key")
        .map_err(source_err)?;
    let http = Arc::new(Capture::default());
    MouserSource::new(http.clone(), store).search("CRCW060310K0FKEA")?;
    let sent = http.0.lock().map(|r| r.clone()).unwrap_or_default();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, "POST");
    assert_eq!(
        sent[0].url,
        "https://api.mouser.com/api/v1/search/partnumber?apiKey=sample-key"
    );
    assert_eq!(
        sent[0].headers.get("Content-Type").map(String::as_str),
        Some("application/json")
    );
    let body: serde_json::Value = serde_json::from_slice(&sent[0].body).unwrap_or_default();
    assert_eq!(
        body,
        serde_json::json!({"SearchByPartRequest": {"mouserPartNumber": "CRCW060310K0FKEA"}})
    );
    Ok(())
}

#[test]
fn a_kept_mouser_part_with_null_description_lists_with_an_empty_description()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let body = r#"{
        "SearchResults": {
            "Parts": [{
                "ManufacturerPartNumber": "KEPT-MPN",
                "Manufacturer": "Acme",
                "Description": null,
                "Availability": "5 In Stock",
                "DataSheetUrl": "https://example.invalid/d.pdf",
                "ProductDetailUrl": "https://example.invalid/p",
                "PriceBreaks": [{"Quantity": 1, "Price": "$1.00", "Currency": "USD"}]
            }]
        },
        "Errors": []
    }"#;
    let found = search_recorded(body, "KEPT-MPN")?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].mpn, "KEPT-MPN");
    assert!(found[0].description.is_empty());
    Ok(())
}

#[test]
fn a_kept_mouser_part_with_null_mouser_part_number_and_category_lists_with_empty_sku_and_kind(
) -> Result<(), pcbcraft_library::sources::SourceError> {
    let body = r#"{
        "SearchResults": {
            "Parts": [{
                "ManufacturerPartNumber": "KEPT-MPN",
                "MouserPartNumber": null,
                "Manufacturer": "Acme",
                "Description": "still listed",
                "Category": null,
                "Availability": "5 In Stock",
                "DataSheetUrl": "https://example.invalid/d.pdf",
                "ProductDetailUrl": "https://example.invalid/p",
                "PriceBreaks": [{"Quantity": 1, "Price": "$1.00", "Currency": "USD"}]
            }]
        },
        "Errors": []
    }"#;
    let found = search_recorded(body, "KEPT-MPN")?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].mpn, "KEPT-MPN");
    assert!(found[0].sku.is_empty());
    assert!(found[0].kind.is_empty());
    Ok(())
}

#[test]
fn a_kept_mouser_part_with_null_datasheet_url_lists_with_an_empty_datasheet_url()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let body = r#"{
        "SearchResults": {
            "Parts": [{
                "ManufacturerPartNumber": "KEPT-MPN",
                "Manufacturer": "Acme",
                "Description": "still listed",
                "Availability": "5 In Stock",
                "DataSheetUrl": null,
                "ProductDetailUrl": "https://example.invalid/p",
                "PriceBreaks": [{"Quantity": 1, "Price": "$1.00", "Currency": "USD"}]
            }]
        },
        "Errors": []
    }"#;
    let found = search_recorded(body, "KEPT-MPN")?;
    assert_eq!(found.len(), 1);
    assert!(found[0].datasheet_url.is_empty());
    Ok(())
}

#[test]
fn a_kept_mouser_part_with_null_quantity_uses_one_as_the_break_quantity()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let body = r#"{
        "SearchResults": {
            "Parts": [{
                "ManufacturerPartNumber": "KEPT-MPN",
                "Manufacturer": "Acme",
                "Description": "part",
                "Availability": "5 In Stock",
                "DataSheetUrl": "",
                "ProductDetailUrl": "",
                "PriceBreaks": [{"Quantity": null, "Price": "$1.50", "Currency": "USD"}]
            }]
        },
        "Errors": []
    }"#;
    let found = search_recorded(body, "KEPT-MPN")?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].price_breaks.len(), 1);
    assert_eq!(found[0].price_breaks[0].quantity, 1);
    assert!((found[0].price_breaks[0].unit_price - 1.5).abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn a_kept_mouser_part_with_null_price_has_no_price_for_that_break()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let body = r#"{
        "SearchResults": {
            "Parts": [{
                "ManufacturerPartNumber": "KEPT-MPN",
                "Manufacturer": "Acme",
                "Description": "part",
                "Availability": "5 In Stock",
                "DataSheetUrl": "",
                "ProductDetailUrl": "",
                "PriceBreaks": [{"Quantity": 1, "Price": null, "Currency": "USD"}]
            }]
        },
        "Errors": []
    }"#;
    let found = search_recorded(body, "KEPT-MPN")?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].mpn, "KEPT-MPN");
    assert!(found[0].price_breaks.is_empty());
    Ok(())
}

#[test]
fn a_kept_mouser_error_with_null_resource_key_refuses_the_search_without_key_wording()
-> Result<(), pcbcraft_library::sources::SourceError> {
    let body = r#"{
        "Errors": [{"ResourceKey": null}],
        "SearchResults": {
            "Parts": [{
                "ManufacturerPartNumber": "KEPT-MPN",
                "Manufacturer": "Acme",
                "Description": "part",
                "Availability": "5 In Stock",
                "DataSheetUrl": "",
                "ProductDetailUrl": "",
                "PriceBreaks": []
            }]
        }
    }"#;
    let refused = search_recorded(body, "KEPT-MPN");
    assert_eq!(
        refused,
        Err(pcbcraft_library::sources::SourceError::Unavailable(
            "the distributor refused the search".into()
        ))
    );
    Ok(())
}
