# Battleship: Victory at Sea (`v1.0.0-beta`)

A stylized 3D digital tabletop edition of **Battleship: Victory at Sea**, featuring an instant playable **Web 3D Edition** alongside a full cross-platform native **Monorepo** (Windows PC 16:9, Android 9:16, and self-hostable WAN Relay Server) powered by a shared Rust game engine.

Repository: [`https://github.com/RamiHendi/Victory-at-Sea`](https://github.com/RamiHendi/Victory-at-Sea)

---

## Highlights & Gameplay Rules

- **Two Selectable Battle Modes:**
  - **1. Long Battle:** 1 shot per round for classic paced tactical duels.
  - **2. Quick Battle:** 2 shots per round for high-tempo salvos.
- **Classic Blue vs. Red Hinged Consoles:** Matte anti-glare ocean and radar grids with sculpted 3D warships (Carrier `5`, Battleship `4`, Cruiser `3`, Submarine `3`, Destroyer `2`).
- **Streamlined Fleet Deployment:** Start on an empty player deck while the AI fleet is pre-positioned. Rotate ships live (button, `R`, or right-click) and confirm each vessel simply by picking the next ship from the dock.
- **No-Spoiler Ghosty-Grey Peg Flow:** Place translucent grey pegs on the upright radar and tap/click them again to undo until ready. Press **Confirm / End Turn** to resolve the salvo atomically with view-oriented impact bursts, bomb water splash & naval explosion audio, and a 3-second Ship Hit Declaration overlay.
- **3-Tier Tactical AI:** Easy (Random), Medium (Hunt & Target), and Hard (Probability Heatmap).
- **Automated Cloud Builds (GitHub Actions):** Every push to `main`, release tag (`v*`), or manual workflow trigger automatically compiles and packages both the **Windows PC `.exe`** and the **Android `.apk`**.

---

## Repository Layout

```text
Victory-at-Sea/
├── .github/workflows/
│   ├── ci.yml                  # Web lint/build + Rust fmt, clippy & unit tests
│   └── build-release.yml       # Parallel Windows (.exe) & Android (.apk) builds + GitHub Releases
├── src/                        # Playable 3D Web Edition (React + Three.js + Tailwind)
├── server.ts                   # Express + Vite server for the Web Edition
├── package.json                # Web Edition scripts & dependencies (v1.0.0-beta)
└── monorepo/                   # Cross-platform native Rust + Kotlin workspace
    ├── Cargo.toml              # Rust workspace root (1.0.0-beta)
    ├── crates/
    │   ├── game-core/          # Shared pure-Rust rules engine, Battle Modes & 3-tier AI
    │   ├── relay-server/       # Zero-DB Tokio/Axum WebSocket WAN relay (6-char room codes)
    │   ├── pc-client/          # Native 16:9 Windows/Linux/macOS 3D client (Rust + Bevy 0.15)
    │   └── uniffi-bridge/      # UniFFI 0.28 FFI bridge exposing game-core to Kotlin/Android
    ├── android-client/         # Native 9:16 portrait Android app (Kotlin + Compose + Filament)
    └── docs/PROTOCOL.md        # LAN / WAN / Bluetooth wire protocol specification
```

---

## Running the Web Edition Locally

```bash
npm install
npm run dev
```

Open `http://localhost:3000` in your browser. To build for production:

```bash
npm run lint
npm run build
```

---

## Automated Windows `.exe` & Android `.apk` Builds (GitHub Actions)

You do **not** need Rust or Android Studio installed locally to produce binaries:

1. Push to `main` (or open **Actions -> Build PC (.exe) & Android (.apk) -> Run workflow**).
2. GitHub Actions builds both targets in parallel:
   - **`victory-at-sea-windows-x64`**: Contains `victory-at-sea-pc.exe` and `relay-server.exe`.
   - **`victory-at-sea-android-apk`**: Contains `Victory-at-Sea-Android.apk` (ready to install on Android devices).
3. Pushing a version tag (e.g., `git tag v1.0.0-beta && git push origin v1.0.0-beta`) automatically publishes a **GitHub Release** with both binaries attached.

### Optional Signed Release APK
The workflow always produces an installable Debug APK with zero configuration. To also generate a signed Release APK, add these repository secrets under **Settings -> Secrets and variables -> Actions**:
- `ANDROID_KEYSTORE_BASE64` (base64-encoded `.jks` / `.keystore` file)
- `ANDROID_KEYSTORE_PASSWORD`
- `ANDROID_KEY_ALIAS`
- `ANDROID_KEY_PASSWORD`

---

## Native Monorepo Documentation

See [`monorepo/README.md`](monorepo/README.md) for detailed architecture diagrams, local Rust/Android build commands, and [`monorepo/docs/PROTOCOL.md`](monorepo/docs/PROTOCOL.md) for multiplayer networking details.

## License

Licensed under the [GNU General Public License v3.0 (GPL-3.0)](LICENSE).
