//! Part services offer search links only; tests stay offline.
use pcbcraft_library::part_services::{PART_SERVICES, part_service};

#[test]
fn library_tests_use_fixtures_and_never_reach_samacsys() -> Result<(), String> {
    let service = part_service("component-search-engine").ok_or("missing SamacSys row")?;
    assert!(service.archive);
    assert_eq!(
        service.search_url("ESP32-WROOM-32E").as_deref(),
        Some("https://componentsearchengine.com/search?term=ESP32-WROOM-32E")
    );
    for each in &PART_SERVICES {
        assert!(
            each.search_prefix.starts_with("https://"),
            "{} must use https",
            each.id
        );
        assert!(
            each.search_url("ab")
                .is_some_and(|u| u.starts_with(each.search_prefix)),
            "{} search stays a static address",
            each.id
        );
    }
    Ok(())
}
