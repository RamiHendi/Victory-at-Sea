# Battleship: Victory at Sea (`v1.0.0-beta`)

A modern, stylized 3D, cross-platform digital tabletop edition of **Battleship: Victory at Sea** built with a shared **Rust** core (`game-core`), a **Bevy 3D** widescreen PC client (`16:9`), a native **Kotlin + Jetpack Compose + Filament/SceneView** portrait Android client (`9:16`) bound via **UniFFI**, and a zero-database **Tokio/Axum** WAN relay server.

---

## Monorepo Directory Structure

```text
battleship-victory-at-sea/
├── Cargo.toml                              # Root workspace (version = "1.0.0-beta")
├── .gitignore                              # Rust, Android/Gradle, UniFFI & IDE ignore rules
├── LICENSE                                 # GNU General Public License v3.0 (GPL-3.0)
├── CHANGELOG.md                            # v1.0.0-beta release notes & versioning policy
├── README.md                               # Architecture, build & deployment guide
├── .github/
│   └── workflows/
│       └── ci.yml                          # Rust fmt, clippy, cargo test & Android lint
├── docs/
│   └── PROTOCOL.md                         # Wire framing, TurnResolution, LAN/WAN/BT spec
├── assets/
│   ├── models/                             # Optional drop-in .glb/.gltf warship & console overrides
│   ├── audio/                              # Optional custom .wav/.ogg overrides (ocean, splash, explosion)
│   └── branding/                           # Logo crest, 16:9 PC & 9:16 Mobile splash artwork
├── crates/
│   ├── game-core/                          # Pure Rust rules engine (transport-agnostic)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs                      # Public API & version constant ("1.0.0-beta")
│   │       ├── types.rs                    # Coord, ShipType, PlayerColor (Blue/Red), PegState
│   │       ├── board.rs                    # 10x10 fleet validation, ship placement, hit tracking
│   │       ├── state.rs                    # 2-shot toggle_pending_peg & confirm_turn -> TurnResolution
│   │       ├── ai.rs                       # Easy (Random), Medium (Hunt/Target), Hard (Heatmap)
│   │       └── protocol.rs                 # Serde/Bincode ClientMessage & ServerMessage envelopes
│   ├── relay-server/                       # Zero-DB Tokio/Axum WebSocket relay for WAN rooms
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── main.rs                     # CLI flags, port binding, graceful shutdown
│   │       ├── rooms.rs                    # 6-char room codes (e.g. NAVY-42), host/guest pairing
│   │       └── ws.rs                       # Frame forwarding, disconnect cleanup, heartbeat
│   ├── pc-client/                          # Native 3D PC client (Rust + Bevy, 16:9 widescreen)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── main.rs                     # 16:9 window (1280x720 / 1920x1080) & Bevy plugin setup
│   │       ├── camera.rs                   # Wide-angle console framing & smooth focus transitions
│   │       ├── console_3d.rs               # Procedural Red/Blue hinged cases, grids, ships & pegs
│   │       ├── asset_loader.rs             # Procedural fallback + drop-in .glb/.gltf override loader
│   │       ├── audio.rs                    # Procedural WAV synth + looping ocean + splash/explosion SFX
│   │       ├── particles.rs                # Turn-end water splash & fiery explosion bursts
│   │       ├── hud.rs                      # Peg counter (0/2 -> 2/2), Confirm End Turn, 3s hit overlay
│   │       └── net/
│   │           ├── mod.rs                  # Unified Transport trait
│   │           ├── lan.rs                  # UDP broadcast / mDNS auto-discovery + TCP host/join
│   │           ├── wan.rs                  # WebSocket client for 6-char room codes
│   │           └── bluetooth.rs            # Desktop Bluetooth (btleplug / RFCOMM wrapper)
│   └── uniffi-bridge/                      # UniFFI wrapper exposing game-core to Kotlin/Android
│       ├── Cargo.toml
│       ├── src/
│       │   └── lib.rs                      # Thread-safe GameSession FFI handle & UDL/proc-macro exports
│       └── build.rs
└── android-client/                         # Native Android 3D client (9:16 portrait locked)
    ├── settings.gradle.kts
    ├── build.gradle.kts
    └── app/
        ├── build.gradle.kts                # versionName = "1.0.0-beta"
        └── src/main/
            ├── AndroidManifest.xml         # screenOrientation="portrait" + LAN/BT permissions
            ├── java/com/victoryatsea/
            │   ├── MainActivity.kt         # Edge-to-edge 9:16 host activity
            │   ├── ui/
            │   │   ├── TitleScreen.kt      # Splash menu (Single Player, Multiplayer, Rules, Settings)
            │   │   ├── BattleHud.kt        # Thumb-friendly Pegs Placed (0/2) & Confirm End Turn
            │   │   ├── ShipHitOverlay.kt   # 3-second auto-fading hit ship visual & name banner
            │   │   └── LobbySheet.kt       # LAN 1-click list, WAN room code, Bluetooth picker
            │   ├── render/
            │   │   ├── TabletopScene.kt    # Filament/SceneView 9:16 stacked upright/lower consoles
            │   │   └── MeshFactory.kt      # Procedural Red/Blue cases, ships, ghosty-grey/red/white pegs
            │   ├── audio/
            │   │   └── NavalAudioEngine.kt # Synthesized PCM ocean loop + splash/explosion SFX
            │   └── net/
            │       ├── LanDiscovery.kt     # Android NsdManager + UDP socket discovery
            │       ├── WanClient.kt        # OkHttp WebSocket relay client
            │       └── BluetoothTransport.kt # Android RFCOMM BluetoothServerSocket / BluetoothSocket
            └── res/
```

---

## System Architecture (ASCII)

```text
+---------------------------------------------------------------------------------------------------+
|                           BATTLESHIP: VICTORY AT SEA (v1.0.0-beta)                                |
+---------------------------------------------------------------------------------------------------+
|                                                                                                   |
|  +------------------------------------------+        +------------------------------------------+ |
|  |         PC CLIENT (crates/pc-client)     |        |      ANDROID CLIENT (android-client)     | |
|  |  Rust + Bevy Engine (16:9 Widescreen)    |        |  Kotlin + Compose + Filament (9:16 Lock) | |
|  |  - Red/Blue Hinged 3D Consoles           |        |  - Stacked Upright/Lower 3D Consoles     | |
|  |  - Ghosty-Grey Peg Toggle & Undo (0..2)  |        |  - Touch Peg Toggle & Undo (0..2)        | |
|  |  - Confirm End Turn -> Reveal & 3s HUD   |        |  - Confirm End Turn -> Reveal & 3s HUD   | |
|  |  - Procedural Ocean Loop + Splash/Boom   |        |  - Procedural PCM Ocean + Splash/Boom    | |
|  +--------------------+---------------------+        +--------------------+---------------------+ |
|                       | Direct Rust Crate                                 | UniFFI (JNI / .so)    |
|                       v                                                   v                       |
|  +----------------------------------------------------------------------------------------------+ |
|  |                        SHARED CORE (crates/game-core - Pure Rust)                            | |
|  |  - 10x10 Fleet Placement Validation & Red/Blue Color Assignment                              | |
|  |  - Interactive 2-Shot Turn Machine: toggle_pending_peg(coord) & confirm_turn()               | |
|  |  - Delayed TurnResolution { results: Vec<ShotResult>, winner: Option<PlayerId> }             | |
|  |  - 3-Tier AI Engine: Easy (Random) | Medium (Hunt & Target) | Hard (Probability Heatmap)     | |
|  |  - Transport-Agnostic Serde Packets (JSON / Bincode)                                         | |
|  +--------------------+-----------------------------+---------------------------+---------------+ |
|                       |                             |                           |                 |
|         +-------------+-------------+  +------------+------------+  +-----------+-----------+     |
|         |    LAN MULTIPLAYER        |  |    WAN MULTIPLAYER      |  | BLUETOOTH MULTIPLAYER |     |
|         | UDP Broadcast / mDNS      |  | 6-Char Code (NAVY-42)   |  | Direct P2P RFCOMM/BLE |     |
|         | Direct LAN TCP Peer       |  | crates/relay-server     |  | Offline PC <-> Android|     |
|         | (Zero Port Forwarding)    |  | (Tokio + Axum WS Relay) |  | & Android <-> Android |     |
|         +---------------------------+  +-------------------------+  +-----------------------+     |
+---------------------------------------------------------------------------------------------------+
```

---

## Core Gameplay Rules (Long Battle & Quick Battle)

1. **Classic Retro Consoles:** Player 1 commands the **Blue** hinged tabletop console; Player 2 / AI commands the **Red** console.
2. **Selectable Battle Modes:**
   - **1. Long Battle:** 1 shot per round for classic paced tactical duels.
   - **2. Quick Battle:** 2 shots per round for high-tempo double-salvo play.
3. **Fleet Composition:** Carrier (`5`), Battleship (`4`), Cruiser (`3`), Submarine (`3`), Destroyer (`2`).
4. **Interactive Pending Pegs (No Spoilers):**
   - Clicking/tapping an empty tracking cell places a translucent **ghosty-grey 3D peg** (`0/1 -> 1/1` in Long Battle or `0/2 -> 1/2 -> 2/2` in Quick Battle).
   - Clicking/tapping an existing ghosty-grey peg **undoes and removes it**, allowing unlimited adjustments before confirming.
   - Zero hit/miss results, sounds, or particle effects trigger during peg placement or undo.
5. **Confirm / End Turn Resolution:**
   - Once the round's required pegs are placed (or all remaining unshot cells), press **Confirm / End Turn**.
   - `game-core::confirm_turn()` emits `TurnResolution { results, winner }` atomically.
   - Pending pegs transform into solid **Red (Hit)** or solid **White (Miss)** pegs, triggering view-oriented water splash / fire explosion particles, synthesized naval SFX, and a **3-second auto-fading Ship Hit Declaration overlay** displaying the hit ship's silhouette and class name.

---

## Quick Start & Build Commands

### 1. Run Core Tests
```bash
cargo test --workspace
```

### 2. Run the WAN Relay Server (Self-Hostable)
```bash
cargo run --release -p relay-server -- --bind 0.0.0.0:7878
```

### 3. Run the 3D PC Client (16:9 Widescreen)
```bash
cargo run --release -p pc-client
```

### 4. Build the Android Native Library (UniFFI) & APK (9:16 Portrait)
```bash
# Install Android targets & cargo-ndk once:
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk

# Build Rust UniFFI shared libraries into jniLibs & generate Kotlin bindings:
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 \
  -o android-client/app/src/main/jniLibs \
  build --release --lib -p uniffi-bridge

cargo run -p uniffi-bridge --features bindgen-cli --bin uniffi-bindgen -- generate \
  --library android-client/app/src/main/jniLibs/arm64-v8a/libuniffi_bridge.so \
  --language kotlin \
  --out-dir android-client/app/src/main/java

# Build debug APK (or let GitHub Actions build it automatically!):
cd android-client && gradle assembleDebug
```

---

## Versioning & Release Roadmap

- **`v1.0.0-beta` (`1.0.0-beta`):** Initial open-source cross-platform beta release across PC (16:9), Android (9:16), and WAN Relay.
- **Decimal Increments (`1.1`, `1.2`, ...):** Bug fixes, AI heatmap tuning, custom audio polish, and UX refinements.
- **Major Releases (`2.0`, `3.0`, ...):** Major gameplay modes (Salvo variants, Commander perks), drop-in `.glb` fleet cosmetic packs, ranked WAN lobbies, and campaign missions.

## License

Licensed under the [GNU General Public License v3.0 (GPL-3.0)](LICENSE).
