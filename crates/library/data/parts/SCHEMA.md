# Cited built-in part file (schema = 1)

File suffix: `.pcbcraft-part.toml` (TOML only in this slice).

## Required provenance

| Field | Meaning |
| --- | --- |
| `[datasheet].url` | Maker datasheet URL (https) |
| `[datasheet].revision` | Document id or edition on the cover |
| `[datasheet].retrieved` | ISO date when the table was captured |

Validation refuses a file when `url` or `revision` is empty.

## Part

- `[part]`: `id`, `manufacturer`, `mpn`, optional `description`, `keywords`, and `dock_category` (`ic_mcu` when omitted; op amps use `ic_analog`)
- `[[package]]`: one row per placeable package variant (`id`, `label`, `land_pattern_family`, dimensions in mm, `pin_count`)
- `[[package.pin]]`: pins for that package only (`number`, `name`, `kind` as `PinKind`)

Optional `[limits]`: supply and logic fields the rule checks may read later (`vdd_min`, `vdd_max`, `vih_min`, `vil_max` as strings; empty when not cited).

## Generation

Footprints use `generate_footprint` with nominal IPC density. Symbols place pins on a 2.54 mm grid with names and electrical types from the file.
