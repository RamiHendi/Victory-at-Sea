# Changelog

All notable changes to **Battleship: Victory at Sea** will be documented in this file.

## Versioning Policy

- **Initial Public Beta:** `1.0.0-beta` (`v1.0-beta`)
- **Decimal Incremental Releases (`1.1`, `1.2`, `1.3`, ...):** Small bug fixes, AI probability tuning, audio/SFX refinements, camera framing polish, and minor quality-of-life improvements.
- **Major Releases (`2.0`, `3.0`, ...):** Game-changing additions and architectural overhauls (e.g., Salvo/Commander special abilities, ranked matchmaking, custom `.glb` fleet packs, cross-platform replays, and co-op 2v2 naval campaigns).

---

## [1.0.0-beta] - Initial Beta Release

### Added
- **Monorepo Workspace (`Cargo.toml` at `1.0.0-beta`):**
  - `crates/game-core`: Transport-agnostic Rust state machine with Red/Blue console assignment, 2-shot `toggle_pending_peg(coord)` placement/undo, delayed `confirm_turn()` resolution returning `TurnResolution { results, winner }`, 3-tier AI (Easy / Medium / Hard Heatmap), and `serde` wire packets.
  - `crates/relay-server`: Zero-database Tokio/Axum WebSocket relay supporting 6-character WAN room codes (e.g., `NAVY-42`).
  - `crates/pc-client`: Bevy 3D desktop edition framed for **16:9 widescreen** monitors with hinged Red/Blue consoles, procedural ships & pegs, looping ocean ambience, splash/explosion SFX, 3-second ship-hit overlay, and LAN/WAN/Bluetooth multiplayer.
  - `crates/uniffi-bridge` + `android-client`: Native Kotlin + Jetpack Compose + Filament/SceneView edition locked to **9:16 portrait** orientation binding directly to `game-core` via UniFFI.
- **Core Tabletop Rules & UX:**
  - Selectable **Long Battle** (1 shot/round) and **Quick Battle** (2 shots/round) modes synced across Web, PC, and Android.
  - Interactive ghosty-grey pending pegs with unlimited undo and zero spoilers until **Confirm / End Turn** is pressed.
  - Turn-end reveal transitions pending pegs to solid **Red (Hit)** or **White (Miss)** with view-oriented water splash / fire explosion particles, bomb water splash & naval explosion SFX, and a 3-second Ship Hit Declaration overlay.
- **CI, Automated Builds & Documentation:**
  - Root GitHub Actions workflows (`/.github/workflows/ci.yml` and `/.github/workflows/build-release.yml`) for Web checks, Rust tests/clippy, and automated parallel Windows `.exe` + Android `.apk` builds & GitHub Releases.
