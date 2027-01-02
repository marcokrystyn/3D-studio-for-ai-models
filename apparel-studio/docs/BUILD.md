# Build

Rust 1.88 or newer, nothing else. No C compiler, no Python, no CUDA.

```
cd apparel-studio
cargo build --release
cargo test --workspace
```

The program is `target/release/apparel-studio`. Tests need no model and no network. The OpenSCAD test is skipped when OpenSCAD is missing.

With the `windows-gnu` toolchain some dependencies need `dlltool` with an assembler from MinGW. The usual `windows-msvc` toolchain does not.

## Desktop

```
cd apps/desktop
npx @tauri-apps/cli@2 build
```

On Linux first `libwebkit2gtk-4.1-dev librsvg2-dev libayatana-appindicator3-dev patchelf`. The interface goes to `apps/desktop/dist`, or change `frontendDist` in `tauri.conf.json`.

Sizes without models: 7.7 MB for Windows, 6.8 MB for macOS (Apple chips), 85 MB for Linux. An AppImage carries its own copy of the web view, so it cannot get under 20 MB. A `.deb` would, add `deb` to `targets`.

## Release

1. Set the version in `tauri.conf.json`, `apps/desktop/src-tauri/Cargo.toml` and `Cargo.toml`.
2. Push the tag `v0.1.0`. The workflow makes a draft release with an installer for each system.
3. Try the installers, then publish the draft. Automatic updates read `latest.json` from the latest published release.

For the beta channel put `latest.json` into a release with the tag `beta`.

## Keys

Never in the repository. Settings > Secrets and variables > Actions:

| Name | Kind | What for |
| --- | --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | secret | signature of updates, `npx @tauri-apps/cli@2 signer generate` |
| `APPAREL_STUDIO_UPDATER_KEY` | variable | its public half |
| `APPAREL_STUDIO_PUBLIC_KEY` | variable | public half of the licence key, 32 bytes in base64url |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | secret | signature and notarisation for macOS |

Without them everything builds, but macOS and Windows warn about an unknown publisher and updates are off. Signing for Windows is not set up, because it depends on the kind of certificate you buy.

## Licence

A JWT with the header `{"alg":"EdDSA","typ":"JWT"}` and the claims `email`, `tier`, `expires` (Unix seconds) and `pack_ids`, signed with Ed25519. The user saves it as `~/.apparel-studio/license.jwt`. A build without the public key does not use licences. The result is only shown, nothing is locked yet.
