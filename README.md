# delulu_shell_lib

Shared multiplatform Tauri v2 plugin, in-process `delulu_core` runtime, `libmpv` player engine, and TypeScript bindings for **Delulu**.

## Overview

`delulu_shell_lib` bridges `delulu_core` with the frontend UI across Desktop and Mobile:

- **In-Process Runtime:** Embeds `delulu_core::runtime::Core` on a background Tokio task (`DesktopInProcessRunner` / `MobileInProcessRunner`) with OS credential storage (`OsKeyringStore`).
- **Player Engine:** Native `libmpv` integration with Direct3D 11 underlay, subtitles, shaders, and audio device control.
- **IPC & Deep Links:** Tauri command bridge, WebSocket/HTTP client, Discord Rich Presence, and `delulu://` deep-link handling.
- **TypeScript Bindings:** Typed `@delulu/shell` API under `bindings/`.

## Windows Build Note

`libmpv-2.dll` (>100 MB) is excluded from Git and automatically downloaded from the `v1.0.1` release asset into `mpv-x64/` during `cargo build` if missing.

## License

Licensed under the [GNU General Public License v3.0](LICENSE).
