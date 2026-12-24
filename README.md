# delulu_shell_lib

Shared multiplatform Rust runtime, bridge, `libmpv` player engine, and TypeScript bindings for **Delulu** (Desktop & Mobile).

## Overview

`delulu_shell_lib` connects `delulu_core` with client apps across Desktop (Tauri) and Mobile (Android/iOS JNI):

- **In-Process Runtime:** Embeds `delulu_core::runtime::Core` on a background Tokio task (`DesktopInProcessRunner` / `MobileInProcessRunner`) with platform credential storage (`OsKeyringStore` / sandbox keystore).
- **Player Engine:** Native `libmpv` integration with Direct3D 11 underlay, subtitles, shaders, and audio device control.
- **Bridge & Integrations:** Typed HTTP/WS bridge to `delulu_core`, native JNI entrypoints for Android, Discord Rich Presence, and `delulu://` deep-link handling.
- **TypeScript Bindings:** Shared `@delulu/shell` client API under `bindings/`.

## Windows Build Note

`libmpv-2.dll` (>100 MB) is excluded from Git and automatically downloaded from the `v1.0.1` release asset into `mpv-x64/` during `cargo build` if missing.

## License

Licensed under the [GNU General Public License v3.0](LICENSE).
