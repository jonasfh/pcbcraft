//! Stories for project-library part records: verification badge and Verify now.
use super::super::*;
use super::support::{
    frame, leftmost_painted_text_center_filtered, paints_text, paints_while_hovering, scrolled_to,
    show_tooltips_immediately,
};
use super::workbench::{centre_of, settled};
use pcbcraft_library::{
    LandPatternDensity, LandPatternParams, Model3dRef, ParamBody, PinKind, PinSpec, Requirement,
    generate_footprint, part_from_library_bundle,
};
use pcbcraft_mcp::SharedSession;
use serde_json::json;

pub(super) fn seed_soic8_part_record(
    shared: &SharedSession,
    mpn: &str,
    remove_pad_eight: bool,
) -> Result<Id, String> {
    let p = LandPatternParams {
        name: "SOIC8".into(),
        pitch: 1.27,
        pin_count: 8,
        body_length: 4.9,
        body_width: 3.9,
        ..Default::default()
    };
    let mut footprint = generate_footprint("soic", LandPatternDensity::Nominal, &p)?;
    if remove_pad_eight {
        footprint.pads.retain(|pad| pad.number != "8");
    }
    let symbol = pcbcraft_library::SymbolDefinition {
        name: "U8".into(),
        reference: "U".into(),
        value: "TEST".into(),
        description: String::new(),
        keywords: String::new(),
        footprint: footprint.name.clone(),
        set: String::new(),
        pins: (1..=8)
            .map(|n| pcbcraft_library::SymbolPin {
                number: n.to_string(),
                name: format!("P{n}"),
                position: pcbcraft_geom::Point::new(0.0, 0.0),
                angle: 0.0,
                length: 2.54,
                electrical_type: "passive".into(),
                unit: 1,
                body_style: 1,
                graphical_style: "line".into(),
                visible: true,
            })
            .collect(),
        graphics: vec![],
        extends: None,
        raw_source: String::new(),
        unsupported: vec![],
        retained: vec![],
    };
    let (mut part, _) = part_from_library_bundle(
        1,
        symbol.clone(),
        footprint.clone(),
        "TestMfg",
        mpn,
        "https://example.com/r.pdf",
        vec![],
    )?;
    part.mpn_source = pcbcraft_library::MpnSource::Library;
    part.pins = (1..=8)
        .map(|n| PinSpec {
            number: n.to_string(),
            name: format!("P{n}"),
            pads: vec![n.to_string()],
            kind: PinKind::Passive,
            library_type: "passive".into(),
            unit: None,
        })
        .collect();
    part.model3d = Some(Model3dRef::Parametric {
        body: ParamBody::from_key(&part.package_key, "ic"),
    });
    part.requirements.push(Requirement {
        kind: "decoupling".into(),
        detail: "100 nF on each supply".into(),
        source: "4".into(),
    });
    part.id = 0;
    let part_json = serde_json::to_value(&part).map_err(|e| e.to_string())?;
    let mut s = shared.lock().map_err(|_| "session lock".to_string())?;
    s.project.library.symbols.push(symbol);
    s.project.library.footprints.push(footprint);
    let out = s
        .execute("part.add", json!({"part": part_json}), None)
        .map_err(|e| e.to_string())?;
    let id = out
        .pointer("/result/id")
        .and_then(serde_json::Value::as_u64)
        .ok_or("part.add should return an id")?;
    Ok(id)
}

#[test]
fn a_newcomer_sees_why_a_part_is_not_verified() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let part_id = seed_soic8_part_record(&shared, "TEST-SOIC8-BAD", true)?;
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.change_tab(Tab::Library);
    let ctx = egui::Context::default();
    settled(&ctx, &mut app);
    assert!(
        paints_text(&ctx, &mut app, "TEST-SOIC8-BAD")?,
        "the library lists the part record as a card"
    );
    assert!(
        paints_text(&ctx, &mut app, "Unverified")?,
        "the library card carries the unverified badge"
    );
    let card_tip = t!("part.record.unverified.tip");
    let pill_at = leftmost_painted_text_center_filtered(&ctx, &mut app, "Unverified", |c| {
        c.x > 120.0 && c.x < 720.0
    })?
    .ok_or("the library card should paint the Unverified pill")?;
    assert!(
        paints_while_hovering(&ctx, &mut app, pill_at, &card_tip)?,
        "hovering the library card pill shows the same tip as the properties badge"
    );
    assert!(
        app.libws
            .compare_3d
            .has_mesh_for(&format!("part-record-3d|{part_id}")),
        "the library card draws a 3D thumbnail from the record's model"
    );
    app.library_open_part(&ctx, &library_dock::Card::Record(part_id));
    settled(&ctx, &mut app);
    assert!(
        paints_text(&ctx, &mut app, "Unverified")?,
        "properties name the unverified state"
    );
    assert!(
        scrolled_to(&ctx, &mut app, "Verify now")?,
        "Verify now stays visible in the aside"
    );
    let pad_reason = "pin 8 claims pad 8 which is not on footprint";
    assert!(
        !paints_text(&ctx, &mut app, pad_reason)?,
        "the pad mismatch stays hidden until Verify now runs"
    );
    let out = settled(&ctx, &mut app);
    let at = centre_of(&out, "Verify now", f32::MAX).ok_or("Verify now visible")?;
    for pressed in [true, false] {
        let event = egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = frame(&ctx, &mut app, vec![event], egui::Modifiers::NONE);
    }
    for _ in 0..32 {
        settled(&ctx, &mut app);
        if paints_text(&ctx, &mut app, pad_reason)? {
            return Ok(());
        }
    }
    Err("Verify now should name the pin missing its pad".into())
}

/// How many times `needle` is painted as one text shape this frame.
fn painted_count(ctx: &egui::Context, app: &mut App, needle: &str) -> usize {
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    output
        .shapes
        .iter()
        .filter(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == needle))
        .count()
}

/// How many named controls match `id` this frame.
fn control_count(ctx: &egui::Context, app: &App, id: &str) -> usize {
    super::audit::controls(ctx, app)
        .into_iter()
        .filter(|c| c.id.as_deref() == Some(id))
        .count()
}

#[test]
fn a_newcomer_sees_maker_and_part_number_once_when_linked() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared.clone(), Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    let part_id = seed_soic8_part_record(&shared, "TEST-SOIC8", false)?;
    app.refresh();
    let resistor = app
        .project
        .components
        .iter()
        .find(|c| c.reference.starts_with('R'))
        .map(|c| c.id)
        .ok_or("the practice design carries a resistor")?;
    assert!(
        app.tool_call(
            "part.attach",
            json!({"component": resistor, "part": part_id}),
        ),
        "linking should succeed: {}",
        app.message
    );
    app.change_tab(Tab::Pcb);
    app.select(Some(
        app.project
            .board
            .footprints
            .iter()
            .find(|f| f.component == resistor)
            .ok_or("the resistor has a footprint")?
            .id,
    ));
    let ctx = egui::Context::default();
    settled(&ctx, &mut app);
    assert_eq!(
        painted_count(&ctx, &mut app, "TestMfg"),
        1,
        "manufacturer from the record should paint once: {}",
        app.message
    );
    assert_eq!(
        painted_count(&ctx, &mut app, "TEST-SOIC8"),
        1,
        "part number from the record should paint once: {}",
        app.message
    );
    assert_eq!(
        control_count(&ctx, &app, "textinput:Manufacturer"),
        0,
        "Sourcing should not repeat the maker field when linked"
    );
    assert_eq!(
        control_count(&ctx, &app, "textinput:Manufacturer part number"),
        0,
        "Sourcing should not repeat the part number field when linked"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_maker_and_part_number_once_on_a_linked_project_library_card()
-> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared.clone(), Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    let part_id = seed_soic8_part_record(&shared, "TEST-SOIC8", false)?;
    app.refresh();
    let at = app.schematic.center;
    app.run(
        "part.place",
        json!({
            "target": "schematic",
            "position": {"x": at.x, "y": at.y},
            "name": "U8"
        }),
    );
    app.refresh();
    let component = app
        .project
        .components
        .iter()
        .find(|c| {
            c.library_symbol
                .as_ref()
                .is_some_and(|s| s.definition.name == "U8")
        })
        .map(|c| c.id)
        .ok_or("U8 should be on the schematic")?;
    assert!(
        app.tool_call(
            "part.attach",
            json!({"component": component, "part": part_id}),
        ),
        "linking should succeed: {}",
        app.message
    );
    app.tool_call(
        "component.set_sourcing",
        json!({"id": component, "manufacturer": "CompMfg", "mpn": "COMP-1"}),
    );
    app.refresh();
    let sym = app
        .project
        .library
        .symbols
        .iter()
        .find(|s| s.name == "U8")
        .cloned()
        .ok_or("the project library carries U8")?;
    app.change_tab(Tab::Library);
    let ctx = egui::Context::default();
    settled(&ctx, &mut app);
    app.library_open_part(&ctx, &library_dock::Card::Project(Box::new(sym)));
    settled(&ctx, &mut app);
    assert_eq!(
        painted_count(&ctx, &mut app, "CompMfg"),
        1,
        "component maker should paint once in the Library Sourcing aside: {}",
        app.message
    );
    assert_eq!(
        painted_count(&ctx, &mut app, "COMP-1"),
        1,
        "component part number should paint once in the Library Sourcing aside: {}",
        app.message
    );
    assert_eq!(
        control_count(&ctx, &app, "textinput:Manufacturer"),
        1,
        "Sourcing should keep the maker field on a project library card"
    );
    assert_eq!(
        control_count(&ctx, &app, "textinput:Manufacturer part number"),
        1,
        "Sourcing should keep the part number field on a project library card"
    );
    Ok(())
}

#[test]
fn a_newcomer_hovers_the_verification_pill_without_the_pick_tooltip() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let _part_id = seed_soic8_part_record(&shared, "TEST-SOIC8-PILL", true)?;
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.change_tab(Tab::Library);
    let ctx = egui::Context::default();
    show_tooltips_immediately(&ctx);
    settled(&ctx, &mut app);
    let mpn = "TEST-SOIC8-PILL";
    assert!(
        paints_text(&ctx, &mut app, mpn)?,
        "the library lists the part record as a card"
    );
    let card_tip = t!("part.record.unverified.tip");
    let pick_tip = t!("library.dock.pick.tip");
    let pill_at = leftmost_painted_text_center_filtered(&ctx, &mut app, "Unverified", |c| {
        c.x > 120.0 && c.x < 720.0
    })?
    .ok_or("the library card should paint the Unverified pill")?;
    assert!(
        paints_while_hovering(&ctx, &mut app, pill_at, &card_tip)?,
        "hovering the verification pill shows its own tooltip"
    );
    assert!(
        !paints_while_hovering(&ctx, &mut app, pill_at, &pick_tip)?,
        "hovering the verification pill must not paint the card pick tooltip"
    );
    let title_at =
        leftmost_painted_text_center_filtered(&ctx, &mut app, mpn, |c| c.x > 120.0 && c.x < 720.0)?
            .ok_or("the library card should paint the part title")?;
    assert!(
        paints_while_hovering(&ctx, &mut app, title_at, &pick_tip)?,
        "hovering elsewhere on the card still shows the pick tooltip"
    );
    Ok(())
}
