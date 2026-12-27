# Cited built-in part file (schema = 1)

File suffix: `.toml` under `crates/library/data/parts/`, embedded with `include_str!`.

## Required datasheet

| Field | Meaning |
| --- | --- |
| `datasheet.url` | Public datasheet URL |
| `datasheet.edition` | Document title or edition string |
| `datasheet.fetched` | ISO date `YYYY-MM-DD` when pin facts were captured |

## Record

- `part`: chip `id`, `manufacturer`, `mpn`.
- `package`: one or more variants; land pattern family name matches `generate_footprint` (`qfn`, `soic`, and similar).
- `pin`: name, package pin number (or `EP` for exposed pad), `kind` as `PinKind`, optional `datasheet_page`.
- `limits`: optional cited ratings; empty strings when not transcribed.

## Validation

The library crate refuses files when the datasheet URL is empty, a pin number is duplicated, a pin kind is unknown, or land pattern parameters are out of range.