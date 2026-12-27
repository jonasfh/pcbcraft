use pcbcraft_library::BuiltinPartCatalog;

#[test]
fn embedded_avr_catalog_lists_two_microcontrollers() -> Result<(), String> {
    let rows = BuiltinPartCatalog::rows("")?;
    let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["attiny85", "atmega328p"]);
    Ok(())
}
