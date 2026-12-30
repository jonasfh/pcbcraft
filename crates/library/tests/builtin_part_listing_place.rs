//! Built-in rows from `library_listings` name a symbol and footprint for placement.
use pcbcraft_library::listing::ListingSource;
use pcbcraft_library::{generate_builtin_from_listing, library_listings, load_builtin};

#[test]
fn every_builtin_library_listing_names_symbol_footprint_and_package() -> Result<(), String> {
    for listing in library_listings()? {
        assert_eq!(listing.source, ListingSource::Generated);
        assert_eq!(listing.source_id, "builtin-part");
        assert!(
            !listing.package_key.is_empty(),
            "{} has no default package",
            listing.source_ref
        );
        let sym = listing
            .symbol
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{} has no symbol name", listing.source_ref))?;
        let fp = listing
            .footprint
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{} has no footprint name", listing.source_ref))?;
        let generated = generate_builtin_from_listing(&listing)?;
        assert_eq!(generated.symbol.name, sym);
        assert_eq!(generated.footprint.name, fp);
        load_builtin(&listing.source_ref)?;
    }
    Ok(())
}
