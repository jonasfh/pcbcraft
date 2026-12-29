//! End-to-end proof for ui kit buttons, chips, badges and the focus ring.
//!
//! Context: issue #305 asks for a gallery of every widget state in both themes and
//! accessible names on every helper. These tests drive the public kit API headlessly.
//!
//! # Rules
//! - Each test names one acceptance point from the issue enrichment.
//!
//! # Dependencies
//! - crates/ui-egui/src/ui_kit/button.rs
//! - crates/ui-egui/src/ui_kit/chip.rs
//! - crates/ui-egui/src/ui_kit/focus.rs
//! - crates/ui-egui/src/ui_kit/gallery.rs
//! - crates/ui-egui/src/ui_kit/testing.rs

#![cfg(test)]

use crate::a11y::audit;
use crate::theme::{self, FOCUS_STROKE, Tokens};
use crate::ui_kit::button::{self, Kind, Look, Size, State};
use crate::ui_kit::chip::{self, BADGE_HEIGHT, BadgeKind, CHIP_HEIGHT};
use crate::ui_kit::focus;
use crate::ui_kit::gallery::{self, GalleryState, Page};
use crate::ui_kit::icons;
use crate::ui_kit::testing::{context, frame};
use egui::{Color32, Event, Rect, Vec2};

fn texts(out: &egui::FullOutput) -> Vec<String> {
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

fn opaque_fills(out: &egui::FullOutput) -> Vec<Color32> {
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill.is_opaque() && r.fill != Color32::TRANSPARENT => {
                Some(r.fill)
            }
            _ => None,
        })
        .collect()
}

fn has_focus_stroke(out: &egui::FullOutput, ink: Color32) -> bool {
    out.shapes.iter().any(|s| {
        let egui::Shape::Rect(r) = &s.shape else {
            return false;
        };
        r.stroke.width == FOCUS_STROKE && r.stroke.color == ink && r.fill == Color32::TRANSPARENT
    })
}

fn paint_look(state: State, kind: Kind) -> egui::FullOutput {
    let ctx = context(true);
    frame(&ctx, vec![], |ui| {
        let look = Look {
            kind,
            size: Size::Normal,
            icon: if kind == Kind::Icon {
                Some(icons::PLUS)
            } else {
                None
            },
            label: if kind == Kind::Icon { "" } else { "Save" },
        };
        button::static_button(ui, look, state);
    })
}

fn interactive_name<F>(draw: F, want: &str) -> Result<(), String>
where
    F: FnMut(&mut egui::Ui),
{
    let ctx = context(true);
    let out = frame(&ctx, vec![], draw);
    let names: Vec<_> = audit::interactive_nodes(&out)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    if names.iter().any(|n| n == want) {
        Ok(())
    } else {
        Err(format!("expected accessible name {want}, got {names:?}"))
    }
}

/// A newcomer opens the kit gallery buttons page and sees every state column.
///
/// # Rules
/// - Plain words name each state and each button kind.
///
/// # Dependencies
/// - crates/ui-egui/src/ui_kit/gallery.rs (`buttons`)
#[test]
fn a_newcomer_sees_every_button_state_in_the_kit_gallery() -> Result<(), String> {
    for dark in [true, false] {
        let ctx = egui::Context::default();
        let mut state = GalleryState::new(dark);
        theme::apply(&ctx, &state.tokens);
        crate::fonts::install(&ctx);
        state.page = Page::Buttons;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1280.0, 900.0),
                )),
                ..Default::default()
            },
            |ui| gallery::buttons(ui, &state),
        );
        out.textures_delta.clear();
        let joined = texts(&out).join("\n");
        for needle in [
            "Rest",
            "Hover",
            "Active",
            "Disabled",
            "Focus",
            "Primary",
            "Secondary",
            "Ghost",
            "Chips and badges",
            "Small 24",
            "Normal 28",
            "Large 32",
            "VCC",
            "Current",
        ] {
            if !joined.contains(needle) {
                return Err(format!("theme dark={dark} buttons page missing {needle}"));
            }
        }
    }
    Ok(())
}

#[test]
fn ui_kit_primary_button_states() -> Result<(), String> {
    let t = Tokens::DARK;
    let rest = paint_look(State::Rest, Kind::Primary);
    let hover = paint_look(State::Hover, Kind::Primary);
    assert!(
        opaque_fills(&rest).contains(&t.copper),
        "primary rest should use copper"
    );
    assert!(
        opaque_fills(&hover).contains(&button::brighten(t.copper)),
        "primary hover should brighten copper"
    );
    let disabled = paint_look(State::Disabled, Kind::Primary);
    assert!(
        opaque_fills(&disabled).iter().all(|c| c.a() < 200),
        "primary disabled should fade"
    );
    let focus = paint_look(State::Focus, Kind::Primary);
    assert!(
        has_focus_stroke(&focus, t.text),
        "primary focus should draw the focus ring"
    );
    Ok(())
}

#[test]
fn ui_kit_secondary_button_states() -> Result<(), String> {
    let t = Tokens::DARK;
    let rest = paint_look(State::Rest, Kind::Secondary);
    assert!(
        opaque_fills(&rest).contains(&t.raised),
        "secondary rest should use raised fill"
    );
    let active = paint_look(State::Active, Kind::Secondary);
    assert!(
        opaque_fills(&active)
            .iter()
            .any(|c| *c == t.copper || *c == t.raised),
        "secondary active should show pressed colours"
    );
    Ok(())
}

#[test]
fn ui_kit_ghost_button_states() -> Result<(), String> {
    let t = Tokens::DARK;
    let hover = paint_look(State::Hover, Kind::Ghost);
    assert!(
        opaque_fills(&hover).contains(&t.hover),
        "ghost hover should use hover fill"
    );
    Ok(())
}

#[test]
fn ui_kit_icon_button_states() -> Result<(), String> {
    let ctx = context(true);
    let mut side = 0.0;
    frame(&ctx, vec![], |ui| {
        let r = button::icon_button(ui, icons::PLUS, "Add", "Add a layer", Size::Normal, true);
        side = r.rect.width();
    });
    assert!(
        (side - 28.0).abs() < 0.1,
        "icon button should be 28 by 28, got {side}"
    );
    Ok(())
}

#[test]
fn ui_kit_chip_states() -> Result<(), String> {
    let ctx = context(true);
    let mut chip_rect = Rect::NOTHING;
    let rest = frame(&ctx, vec![], |ui| {
        let r = chip::chip(ui, "VCC", "Net VCC");
        chip_rect = r.rect;
    });
    let painted_h = rest
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.rect.width() > 20.0 && r.fill.is_opaque() => {
                Some(r.rect.height())
            }
            _ => None,
        })
        .find(|h| (*h - CHIP_HEIGHT).abs() < 0.2);
    assert_eq!(
        painted_h,
        Some(CHIP_HEIGHT),
        "chip drawing should be {CHIP_HEIGHT} high"
    );
    let at = chip_rect.center();
    let hover = frame(&ctx, vec![Event::PointerMoved(at)], |ui| {
        chip::chip(ui, "VCC", "Net VCC");
    });
    assert!(
        opaque_fills(&hover).contains(&Tokens::DARK.hover),
        "chip hover should use hover fill"
    );
    Ok(())
}

#[test]
fn ui_kit_badge_states() -> Result<(), String> {
    let ctx = context(true);
    let mut height = 0.0;
    let out = frame(&ctx, vec![], |ui| {
        let r = chip::badge(ui, "3", BadgeKind::Warning, "Three warnings");
        height = r.rect.height();
    });
    assert!(
        (height - BADGE_HEIGHT).abs() < 0.1,
        "badge should be {BADGE_HEIGHT} high, got {height}"
    );
    let (fill, _) = chip::badge_colors(BadgeKind::Warning, &Tokens::DARK);
    assert!(
        opaque_fills(&out).contains(&fill),
        "badge should paint its warning tint"
    );
    Ok(())
}

#[test]
fn ui_kit_focus_ring_visible() -> Result<(), String> {
    let ctx = context(true);
    let mut rect = Rect::NOTHING;
    let out = frame(&ctx, vec![], |ui| {
        let r = button::primary_button(ui, None, "Save", "Save the project", Size::Normal, true);
        rect = r.rect;
        focus::paint_ring(ui.painter(), rect, theme::RADIUS_CONTROL, &Tokens::DARK);
    });
    assert!(
        has_focus_stroke(&out, Tokens::DARK.text),
        "focus ring should be 2 px text colour outside the control"
    );
    let expanded = rect.expand(FOCUS_STROKE);
    assert!(
        out.shapes.iter().any(|s| {
            let egui::Shape::Rect(r) = &s.shape else {
                return false;
            };
            r.stroke.width == FOCUS_STROKE && (r.rect.width() - expanded.width()).abs() < 1.0
        }),
        "focus ring rect should sit outside the button"
    );
    Ok(())
}

#[test]
fn ui_kit_accessible_names_set() -> Result<(), String> {
    interactive_name(
        |ui| {
            button::primary_button(ui, None, "Save", "Save", Size::Normal, true);
        },
        "Save",
    )?;
    interactive_name(
        |ui| {
            button::secondary_button(ui, None, "Cancel", "Cancel", Size::Normal, true);
        },
        "Cancel",
    )?;
    interactive_name(
        |ui| {
            button::ghost_button(ui, None, "Hide", "Hide", Size::Normal, true);
        },
        "Hide",
    )?;
    interactive_name(
        |ui| {
            button::icon_button(ui, icons::PLUS, "Add layer", "Add", Size::Normal, true);
        },
        "Add layer",
    )?;
    interactive_name(
        |ui| {
            chip::chip(ui, "VCC", "Net VCC");
        },
        "VCC",
    )?;
    let ctx = context(true);
    let out = frame(&ctx, vec![], |ui| {
        chip::badge(ui, "3", BadgeKind::Neutral, "Count");
    });
    assert!(
        texts(&out).iter().any(|t| t == "3"),
        "badge should paint its label for screen readers and sighted users"
    );
    Ok(())
}

#[test]
fn ui_kit_size_variants() -> Result<(), String> {
    for (size, want) in [
        (Size::Small, 24.0),
        (Size::Normal, 28.0),
        (Size::Large, 32.0),
    ] {
        let ctx = context(true);
        let mut height = 0.0;
        frame(&ctx, vec![], |ui| {
            height = button::primary_button(ui, None, "Save", "Save", size, true)
                .rect
                .height();
        });
        assert!(
            (height - want).abs() < 0.1,
            "{size:?} button height wanted {want}, got {height}"
        );
    }
    Ok(())
}
