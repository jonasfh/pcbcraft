# Craft Launcher integration

PCBCraft may register with Craft Launcher when its maintainers authorize it.
This page records what registration means, what is built today, and what waits on
a decision. The tracking issue is [wdunn001/pcbcraft#14](https://github.com/wdunn001/pcbcraft/issues/14).

## Upstream authorization

Launcher listing needs a yes from Craft Launcher maintainers.
That conversation is linked from issue #14; the decision is still open.
No registration metadata is published until authorization is recorded here.

## Application id

Linux desktop, AppStream metainfo, MIME icons, Wayland `app_id` and Flatpak
must share one reverse-DNS id.

Today the tree uses `io.github.tangency_labs.pcbcraft` everywhere packaging
touches (see `packaging/env.sh` and `assets/platforms/linux/`).
Sibling apps in the launcher use another id prefix; whether PCBCraft may keep
this id or must adopt another prefix is an owner decision.
The answer belongs in this section when it is known.

PCBCraft uses its own name and icons in every launcher entry.
Parent companion trademarks and assets are not copied.

## Artifacts the launcher consumes

Issue [#13](https://github.com/wdunn001/pcbcraft/issues/13) ships native and
browser packages. For launcher listing, stable release URLs must offer at least:

- Windows: an MSI with a fixed upgrade code.
- Linux: Flatpak and/or AppImage, plus the desktop and MIME files under
  `assets/platforms/linux/`.

Until those releases exist on stable URLs, registration stays design-only.

## Opening a design from the OS

The desktop entry runs `pcbcraft %f`. A bare path on the command line opens
that file; a flag value is never read as the path (`apps/pcbcraft/src/main.rs`).

MIME type `application/x-pcbcraft` covers `*.pcbcraft` project files.
Library drops use `*.pcbcraft-lib` when MIME registration for libraries lands
with issue #13.

## Launch URL protocol (optional)

If maintainers want a custom URL scheme, the handler accepts only
`pcbcraft://open?path=...` with a local filesystem path.
Parsing and refusal rules live in `apps/pcbcraft/src/launch_protocol.rs`.
The handler must not pass `--control`, run scripts, or fetch remote URLs.
Paths are bounded like `pcbcraft_io::load` (8 MiB cap and validation).

Paths that are not in `recent-designs.json` (`crates/engine/src/recents.rs`)
should be shown to the user before open.
Wiring the parser to the OS handler waits on authorization.

## Recent designs

Recent projects are stored once in `recent-designs.json` under the user config
folder (`recents_path` in `crates/engine/src/recents.rs`).
A launcher "recents" list should read that file, not a second store.

## Out of scope

- Telemetry to the launcher or third parties.
- Automatic updates beyond what the package format already provides.
- Remote project fetch or arbitrary command execution.