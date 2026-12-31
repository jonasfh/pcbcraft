//! Ultra Librarian is a download-by-hand part service: search links only, no live API.
use pcbcraft_library::part_services::{PART_SERVICES, part_service};
use pcbcraft_library::source_hosts::DOCUMENTED_HOSTS;
use std::path::PathBuf;

#[test]
fn terms_and_interface_documented_before_implementation() -> Result<(), String> {
    let docs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/library-tab.md");
    let text = std::fs::read_to_string(&docs).map_err(|e| e.to_string())?;
    let section = text
        .split("## Part services")
        .nth(1)
        .ok_or("part services section missing from library-tab.md")?;
    assert!(
        section.contains("Ultra Librarian"),
        "library-tab.md should name Ultra Librarian in the part services table"
    );
    assert!(
        section.contains("app.ultralibrarian.com"),
        "library-tab.md should link to the Ultra Librarian site"
    );
    assert!(
        section.to_lowercase().contains("end user")
            || section.to_lowercase().contains("agreement")
            || section.contains("Register"),
        "library-tab.md should mention Ultra Librarian account or terms"
    );
    assert!(
        section.contains("No public interface"),
        "library-tab.md should say Ultra Librarian has no public interface"
    );
    Ok(())
}

#[test]
fn ultra_librarian_search_link_encodes_the_part_number() -> Result<(), String> {
    let service = part_service("ultra-librarian").ok_or("ultra-librarian missing")?;
    assert!(service.archive);
    assert_eq!(service.name, "Ultra Librarian");
    assert_eq!(
        service.search_url("LM358").as_deref(),
        Some("https://app.ultralibrarian.com/search?queryText=LM358")
    );
    assert_eq!(
        service.search_url("a b/c").as_deref(),
        Some("https://app.ultralibrarian.com/search?queryText=a%20b%2Fc")
    );
    Ok(())
}

#[test]
fn fixtures_never_contact_ultra_librarian_service() -> Result<(), String> {
    assert!(
        !DOCUMENTED_HOSTS
            .iter()
            .any(|host| host.contains("ultralibrarian")),
        "Ultra Librarian must not be a documented fetch host"
    );
    let service = part_service("ultra-librarian").ok_or("ultra-librarian missing")?;
    let url = service.search_url("X").ok_or("search url missing")?;
    assert!(
        url.starts_with("https://app.ultralibrarian.com/search?queryText="),
        "expected a search page only, got {url}"
    );
    assert!(
        PART_SERVICES.iter().any(|s| s.id == "ultra-librarian"),
        "Ultra Librarian should stay in the part service table"
    );
    Ok(())
}
