use pcbcraft_library::listing::{
    ListingPackageKeyCompare, compare_listing_package_keys, package_key, package_key_for_footprint,
};
use pcbcraft_library::{
    LandPatternDensity, LandPatternParams, PackageKey, ParamBody, generate_footprint,
};

#[test]
fn soic8_package_key_from_generated_footprint() -> Result<(), String> {
    let p = LandPatternParams {
        name: "SOIC8".into(),
        description: String::new(),
        keywords: String::new(),
        pitch: 1.27,
        pin_count: 8,
        body_length: 4.9,
        body_width: 3.9,
        row_spacing: 0.0,
        lead_width: 0.0,
        pad_length: 0.0,
        lead_diameter: 0.0,
        grid_rows: 0,
        grid_cols: 0,
        thermal_size: 0.0,
    };
    let fp = generate_footprint("soic", LandPatternDensity::Nominal, &p)?;
    let key = PackageKey::from_footprint(&fp)?;
    assert_eq!(key.pin_count, 8);
    assert!((key.pitch_mm - 1.27).abs() < 0.1);
    Ok(())
}

#[test]
fn qfn33_includes_exposed_pad_in_key() -> Result<(), String> {
    let p = LandPatternParams {
        name: "QFN33".into(),
        description: String::new(),
        keywords: String::new(),
        pitch: 0.5,
        pin_count: 32,
        body_length: 5.0,
        body_width: 5.0,
        row_spacing: 0.0,
        lead_width: 0.0,
        pad_length: 0.0,
        lead_diameter: 0.0,
        grid_rows: 0,
        grid_cols: 0,
        thermal_size: 2.5,
    };
    let fp = generate_footprint("qfn", LandPatternDensity::Nominal, &p)?;
    let key = PackageKey::from_footprint(&fp)?;
    assert!(key.exposed_pad_mm > 0.0);
    Ok(())
}

#[test]
fn chip_0603_fixture_key() -> Result<(), String> {
    let text = include_str!("fixtures/R_0805_2012Metric.kicad_mod");
    let fp = pcbcraft_library::read_footprint(text).map_err(|e| e.to_string())?;
    let key = PackageKey::from_footprint(&fp)?;
    assert_eq!(key.pin_count, 2);
    Ok(())
}

#[test]
fn each_footprint_width_matches_only_its_listing() -> Result<(), String> {
    let listings = [
        ("8-SOIC (0.154\", 3.90mm Width)", "SOIC-8_3.9x4.9mm_P1.27mm"),
        (
            "16-SOIC (0.295\", 7.50mm Width)",
            "SOIC-16_7.5x10.3mm_P1.27mm",
        ),
        (
            "20-SSOP (0.209\", 5.30mm Width)",
            "SSOP-20_5.3x7.2mm_P0.635mm",
        ),
    ];
    for (text, footprint_name) in listings {
        let listing_key = package_key(text);
        let fp_key = package_key(footprint_name);
        assert_eq!(
            compare_listing_package_keys(&listing_key.key, &fp_key.key),
            ListingPackageKeyCompare::Same,
            "{text} vs {footprint_name}"
        );
    }
    let narrow_listing = package_key("8-SOIC (0.154\", 3.90mm Width)");
    let wide_fp = package_key("SOIC-8_5.3x6.2mm_P1.27mm");
    assert_eq!(
        compare_listing_package_keys(&narrow_listing.key, &wide_fp.key),
        ListingPackageKeyCompare::Different
    );
    let p = LandPatternParams {
        name: "SOIC-8_3.9x4.9mm_P1.27mm".into(),
        description: String::new(),
        keywords: String::new(),
        pitch: 1.27,
        pin_count: 8,
        body_length: 4.9,
        body_width: 3.9,
        row_spacing: 0.0,
        lead_width: 0.0,
        pad_length: 0.0,
        lead_diameter: 0.0,
        grid_rows: 0,
        grid_cols: 0,
        thermal_size: 0.0,
    };
    let fp = generate_footprint("soic", LandPatternDensity::Nominal, &p)?;
    let measured = package_key_for_footprint(&fp);
    assert_eq!(
        compare_listing_package_keys(&narrow_listing.key, &measured.key),
        ListingPackageKeyCompare::Same
    );
    Ok(())
}

#[test]
fn dip8_fixture_key() -> Result<(), String> {
    let text = include_str!("fixtures/DIP-8_W7.62mm.kicad_mod");
    let fp = pcbcraft_library::read_footprint(text).map_err(|e| e.to_string())?;
    let key = PackageKey::from_footprint(&fp)?;
    assert_eq!(key.pin_count, 8);
    Ok(())
}

/// A wide or narrow body from the name still has leads that reach past it.
#[test]
fn a_named_body_width_keeps_the_leads_outside_the_body() -> Result<(), String> {
    for (name, width) in [
        ("SOIC-16W_7.5x10.3mm_P1.27mm", 7.5),
        ("SOIC-16W-300mil", 7.62),
        ("SOIC-8", 3.9),
    ] {
        let key = PackageKey::from_footprint_name(name)?;
        assert!((key.body_width_mm - width).abs() < 0.01, "{name}: {key:?}");
        assert!(
            (key.lead_span_mm - key.body_width_mm - 2.1).abs() < 0.01,
            "{name}: {key:?}"
        );
        let with_leads = ParamBody::from_key(&key, "ic").mesh();
        let mut bare = key.clone();
        bare.lead_span_mm = bare.body_width_mm;
        let without = ParamBody::from_key(&bare, "ic").mesh();
        assert!(
            with_leads.vertices.len() > without.vertices.len(),
            "{name} has no leads"
        );
    }
    Ok(())
}
