# delulu_shell_lib

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB.svg)](https://v2.tauri.app/)

Shared multiplatform Rust runtime, `delulu_core` bridge, `libmpv` player engine (Windows), and TypeScript bindings for **Delulu** (Desktop & Mobile).

## Overview

`delulu_shell_lib` is the shell layer between `delulu_core` and Delulu's client apps. It starts the core in-process, keeps the active session and profile token inside Rust memory, exposes the core API as typed Tauri commands for the webview, serves the precomputed feed engine, hosts native playback on Windows, publishes Discord Rich Presence, and ships the matching `@delulu/shell` TypeScript bindings. Android apps reach the same runtime through JSON-over-JNI entrypoints. Native playback is implemented only on Windows; every other target compiles against a no-op player stub (`NoopPlayerEngine`) and does not play media.

The crate is a Rust library (`staticlib`, `cdylib`, and `rlib`) consumed by `delulu_desktop` as a Tauri v2 plugin (`delulu_shell_lib::init()` + `delulu_shell_lib::invoke_handler()`). The default Cargo feature is `tauri` (`default = ["tauri"]`), which enables the plugin, the Tauri command handlers, and the webview event sink.

## Features

- **In-process core runtime** — `DesktopInProcessRunner` and `MobileInProcessRunner` bind `delulu_core::runtime::Core` and serve it on a background Tokio task, publishing a `CoreSession` (`port`, `token`, `api_version`, `mode`, `http_url`, `ws_url`) to `RuntimeSessionStore`. The default port is `27650`; desktop scans up to 100 neighbouring ports, and `DELULU_PORT=0` requests an OS-assigned ephemeral port. `get_core_session` waits for the session, probes `GET /api/v1/health` with an 800 ms timeout, and reports `is_online`; if no session exists it falls back to a `standalone` descriptor for port `27650`.
- **Core bridge** — `CoreBridge` wraps the core's loopback REST API with a `reqwest` client (`no_proxy`, 15 s timeout), waits up to 10 s for a session, retries once on a connection error, and attaches `Authorization: Bearer <token>` plus `X-Profile-Token` when a profile is active. Its 61 Tauri command wrappers cover accounts and auth (local account, cloud signup/login, OAuth URL + callback, logout), profiles (setup, select, PIN, release, update, delete), preferences, engine settings and cache clearing, torrent stats subscriptions, SSE stream and subtitle resolution, continue watching, add-on catalog, add-ons (including health checks and API keys), library, watched history, metadata status, trailers, and ratings.
- **Tokens stay in Rust** — `sanitize_tokens` recursively strips response object keys containing `token`, `hash`, `secret`, or `password` before anything reaches the webview; `scrub_internal_url` removes loopback addresses from error messages; the active profile token is held in Rust memory and cleared on `invalid_profile_session` / `no_profile_session`. The TypeScript layer can subscribe to those failures via `setOnProfileSessionExpired`.
- **Feed engine and tiered cache** — `get_home_feed`, `get_movies_feed(page, mood)`, `get_tv_feed(page, mood)`, and `get_random_feed(refresh)` read precomputed payloads from the signed Delulu Edge Gateway (`/v1/feed/home`, `/v1/feed/movies?page=N`, `/v1/feed/tv?page=N`, `/v1/feed/random`). Lookups go through L1 in-memory cache (300 s TTL, 64 entries), L2 disk JSON cache (12 h freshness; stale entries are returned immediately while a background refresh runs), then L3 gateway fetch. Detail and card commands (`get_details_feed`, `get_tv_season_episodes`, `get_person_feed`, `get_player_meta`, `get_media_card`) and `search_catalog` use gateway requests signed with `X-Delulu-Timestamp` and `X-Delulu-Signature` (hex HMAC-SHA256 over `"{pathname}:{timestamp}"`). Search requires at least 2 characters, debounces 220 ms, and caches results for 5 minutes.
- **Windows-only `libmpv` player** — On Windows, `MpvEngine` attaches `libmpv2` to the app window (`vo=gpu-next,gpu`, `gpu-context=d3d11`) and supports playback, seeking, volume, zoom, hardware decoding, NVIDIA scaling (`d3d11vpp`), surround channels, playback buffer sizing, audio device and track selection, external/embedded subtitles with styling and delay, speed, rotation, aspect ratio, deinterlacing, audio normalization, a curved-display GLSL shader (`shaders/virtual_curve.glsl`), and screenshots. It emits `player:time`, `player:state`, `player:video-ready`, `player:ended`, and `player:metadata`. `PlayerEngine` is an OS-neutral trait, but this crate contains no macOS, Linux, or mobile engine: other targets get `NoopPlayerEngine`, a stub whose methods return `Ok(())` or empty defaults without decoding, rendering, or emitting events.
- **Discord Rich Presence** — `DiscordPresenceManager` runs a dedicated background thread and talks to Discord over local IPC (Windows named pipe; Unix socket on macOS/Linux). Activity shows the title, a state line such as `S01E02 · Episode Name`, a release year, or `Watching on Delulu`, plus elapsed timestamps while playing, the poster image, and the Delulu logo. Duplicate activity updates are skipped within the 15 s push interval while the playback position drifts by no more than 3 s; a changed title/state or a larger seek pushes immediately. Connection attempts are retried every 5 s, and the worker reconnects if Discord starts mid-playback. It can be toggled with `presence_set_enabled` or the `show_discord_activity` preference; mobile hosts can register their own transport through `register_mobile_transport`.
- **Deep links** — `parse_deep_link` recognises `delulu://auth/callback`, `delulu://auth/confirm`, and other `delulu://auth` URLs, extracting `code`, `state`, `token_hash`, and `type` from the query string or fragment. Up to 4 authentication callbacks are buffered FIFO for 10 minutes so cold starts do not lose them; `take_pending_auth_callback` drains the buffer and the `delulu://auth/callback` event is the live path. `trigger_deep_link` focuses the `main` window. Other `delulu://` URLs are returned as `Unknown`.
- **Android JNI bridge** — On Android, `src/mobile_jni.rs` exports `nativeInit(cacheDir, dataDir)` and `nativeInvoke(cmd, argsJson)`. Initialization starts `MobileInProcessRunner` with sandbox key/credential stores; invocation dispatches a JSON command subset covering core session, deep links, accounts and auth, profiles, preferences, continue watching, watched history, metadata status, and the home, movies, TV, and details feeds. Responses are `{ "ok": true, "data": ... }` or `{ "ok": false, "error": ... }`.
- **TypeScript bindings** — `@delulu/shell` exposes `registerShellTransport`, `callPlugin`, `Channel`, `listenEvent`, and grouped clients `coreApi`, `engineApi`, `deeplinkApi`, `playerApi`, and `windowApi` (also available as the default `delulu` export). One transport abstraction serves Tauri desktop (`invoke`/`listen`/`Channel`) and the Android NativeModule.
- **Native window helpers** — `app_toggle_fullscreen` and `app_is_fullscreen` emit `window-fullscreen-changed`; on Windows they also switch the DWM corner preference between rounded and square.

## Platform Support

| Target | Runtime | Player | Presence | Notes |
| --- | --- | --- | --- | --- |
| **Windows** | `DesktopInProcessRunner` (in-process core, OS keyring) | `MpvEngine` (`libmpv` + D3D11) | Discord IPC (named pipe) | `libmpv-2.dll` downloaded at build time; DWM fullscreen corner handling |
| **macOS** | `DesktopInProcessRunner` (in-process core, OS keyring) | `NoopPlayerEngine` (stub, no playback) | Discord IPC (Unix socket) | — |
| **Linux** | `DesktopInProcessRunner` spawned by `init()` | `NoopPlayerEngine` (stub, no playback) | Discord IPC (Unix socket) | OS keyring store is a stub here (the master key returns unsupported; credentials are no-ops) |
| **Android** | `MobileInProcessRunner` + JNI (`mobile_jni.rs`) | `NoopPlayerEngine` (stub, no playback) | Host-provided transport (`register_mobile_transport`) | `local_addons: false`; sandbox `.master_key` + `.credentials.json`; `allow_private: true`; no pubkey override passed |
| **iOS** | `MobileInProcessRunner` runtime code (`cfg(android, ios)`) | `NoopPlayerEngine` (stub, no playback) | Host-provided transport | No iOS host bindings are included in this crate |

Only Windows has a real playback engine in this crate. On every other target, `create_player_engine()` returns `NoopPlayerEngine`, which accepts player commands without decoding, rendering, or emitting player events. Hosts on those platforms must supply their own `PlayerEngine` implementation if they want playback.

## Architecture

```text
src/
├── lib.rs              # Tauri plugin init(), invoke_handler(), TauriEventSink
├── commands.rs         # get_core_session, deep-link wrappers, fullscreen helpers
├── events.rs           # ShellEventSink, NoopEventSink, StreamCallback
├── runtime/
│   ├── mod.rs          # CoreSession, RuntimeSessionStore, DEFAULT_CORE_PORT
│   ├── desktop.rs      # DesktopInProcessRunner, OsKeyringStore, runtime env handling
│   └── mobile.rs       # MobileInProcessRunner, sandbox stores, capabilities spec
├── bridge/
│   ├── client.rs       # CoreBridge: REST/SSE/WS client, retries, token sanitization
│   └── commands.rs     # Tauri wrappers over CoreBridge
├── engine/
│   ├── commands.rs     # get_*_feed, get_details_feed, get_media_card, search_catalog, ...
│   ├── feed_client.rs  # Precomputed gateway feeds + feed cache coordination
│   ├── tmdb.rs         # HMAC-signed gateway requests, image URLs, details/cards/person
│   ├── disk_cache.rs   # L1 memory cache, L2 disk cache, cache root resolution, pruning
│   ├── search.rs       # Debounced, cached catalog search
│   ├── layouts/        # Feed pass-throughs and details layout builders
│   └── models.rs       # Feed, details, card, search payload models
├── player/
│   ├── mod.rs          # create_player_engine / create_tauri_player_engine
│   ├── traits.rs       # PlayerEngine trait, config, playback and metadata payloads
│   ├── mpv.rs          # Windows libmpv implementation
│   └── commands.rs     # player_* Tauri commands
├── presence/
│   ├── manager.rs      # DiscordPresenceManager thread, throttling, reconnect logic
│   ├── payload.rs      # Activity rendering and SET_ACTIVITY frames
│   ├── transport.rs    # DiscordTransport trait, desktop IPC transport, mobile hook
│   └── mod.rs          # presence_* Tauri commands
├── deeplink/
│   └── mod.rs          # delulu:// parser, callback buffer/TTL, handle_incoming_url
└── mobile_jni.rs       # Android JNI entrypoints (cfg android)
bindings/               # @delulu/shell TypeScript client (index, ipc, core, engine, ...)
shaders/virtual_curve.glsl
permissions/            # Tauri v2 permission manifests and schema
```

**Request flow:** the webview calls a Tauri command through `invoke` (or the Android host calls `nativeInvoke`) → `bridge` or `engine` command → for core-backed operations, `CoreBridge` sends an HTTP request to `http://127.0.0.1:{port}/api/v1/...` with the bearer token and optional `X-Profile-Token`; feeds, metadata, and search go directly to the Edge Gateway with HMAC headers, backed by the L1/L2 cache. Player commands go to `Arc<dyn PlayerEngine>` (`MpvEngine` on Windows, `NoopPlayerEngine` everywhere else), and player events flow back through a `ShellEventSink` as Tauri events.

### Plugin initialization

`delulu_shell_lib::init()` builds the Tauri v2 plugin named `delulu-shell`. Its setup hook:

1. Manages `RuntimeSessionStore`, `CoreBridge`, `DiscordPresenceManager`, and `Arc<dyn PlayerEngine>` as Tauri state.
2. Spawns a heartbeat task that ticks the presence manager every 15 s.
3. Sets the disk cache root to the app cache directory and spawns a background prune of stale cache files.
4. Spawns the in-process runner: `DesktopInProcessRunner` on Windows, macOS, and Linux, or `MobileInProcessRunner` on Android and iOS, storing the resulting `CoreSession`.

`invoke_handler()` registers 110 commands in total: 61 bridge wrappers, 11 engine commands, 6 session/deep-link/fullscreen commands, 28 player commands, and 4 presence commands.

## Requirements

- **Rust** stable toolchain, edition 2021
- **Cargo** with Git access — `delulu_core` is pulled from GitHub at tag `v0.1.0`
- **Windows:** Rust toolchain plus PowerShell (used by `build.rs` for the `libmpv` download and extraction). `mpv-x64/mpv.lib` is tracked for linking; `mpv-x64/libmpv-2.dll` is not tracked and is downloaded during the build (see below).
- **TypeScript bindings:** source-only (`bindings/*.ts`), compiled by the consuming app's bundler. Peer dependency: `@tauri-apps/api ^2.0.0`.

## Build

```bash
cargo build
```

### Windows `libmpv` download

`libmpv-2.dll` (>100 MB) is excluded from Git. During `cargo build` on Windows, `build.rs` checks for `mpv-x64/libmpv-2.dll`; if it is missing, it downloads `mpv-x64.zip` from the `v1.0.1` GitHub release using PowerShell (`Invoke-WebRequest` + `Expand-Archive`), extracts it into `mpv-x64/`, links against `mpv`, and copies the DLL next to the build output. Override the download URL with `DELULU_MPV_ZIP_URL`. The build fails with a panic if the download does not succeed.

### Build-time configuration

`build.rs` loads `.env.local` / `.env` (via `dotenvy`) for local development and injects two values into the compiled defaults:

| Variable | Description |
| --- | --- |
| `DELULU_GATEWAY_URL` (fallback `CF_EDGE_GATEWAY`) | Base URL of the Delulu Edge Gateway. |
| `DELULU_HMAC_SECRET` | HMAC secret used to sign gateway requests. |

Copy `.env.example` to `.env.local` and fill in your values; `.env` and `.env.local` are gitignored (only `.env.example` is tracked). Debug builds let runtime environment variables override the compiled gateway URL and HMAC secret; release builds use the compiled values.

### Runtime configuration

| Variable | Scope | Description |
| --- | --- | --- |
| `DELULU_PORT` | Desktop runtime | Preferred core port (default `27650`). `0` selects an ephemeral port. |
| `DELULU_DATA_DIR` | Desktop runtime | Core data directory. Defaults to `%LOCALAPPDATA%\Delulu`, the OS local data dir for `com.Delulu.Delulu`, then `delulu_data`. |
| `DELULU_OFFICIAL_PUBKEY` | Desktop runtime | Optional Ed25519 public-key override forwarded to `delulu_core`'s `LocalAddonTrust`. Read from the process environment by the desktop runner (not compiled in by this crate); `delulu_core` only honors it in debug builds, while release builds verify against `delulu_core`'s compile-time pinned key. |
| `DELULU_SUPABASE_URL` / `SUPABASE_URL` | Desktop runtime | Supabase URL for cloud accounts; falls back to the compiled value. |
| `DELULU_SUPABASE_ANON_KEY` / `SUPABASE_ANON_KEY` | Desktop runtime | Supabase anon key; falls back to the compiled value. |
| `DELULU_KEYRING_SERVICE` | Desktop runtime | OS keyring service name (default `Delulu`; master key account is `master_key`). |
| `DELULU_CACHE_DIR` | Runtime | Disk cache root override. Resolution order starts with the host-provided cache dir (Tauri `app_cache_dir()`), then this variable, then platform cache directories. |
| `DELULU_MPV_ZIP_URL` | Windows build | Overrides the `libmpv` archive download URL. |

Debug desktop builds also load `.env.local` (current directory, then walking up from the executable directory) and `.env`. On mobile, directories and config come from the host via `MobileRuntimeConfig` / `nativeInit`.

## Embedding

### Tauri plugin (desktop)

```rust
tauri::Builder::default()
    .plugin(delulu_shell_lib::init())
    .invoke_handler(delulu_shell_lib::invoke_handler())
    .run(tauri::generate_context!())
    .expect("error while running Delulu");
```

The host also forwards inbound `delulu://` URLs to `delulu_shell_lib::deeplink::handle_incoming_url(app, url)` and can attach the player to a window handle with `player_engine.init_window(window_handle)` (see `Platform Support`). `delulu_desktop` calls `init_window(hwnd.0 as isize)` with the main window's HWND.

### TypeScript client

Register a transport once at startup, then use the grouped APIs:

```ts
import { invoke, Channel } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { registerShellTransport, coreApi, engineApi } from '@delulu/shell';

registerShellTransport({
    invoke,
    listen: (eventName, handler) => listen(eventName, (event) => handler(event.payload)),
    createChannel: (onMessage) => {
        const channel = new Channel();
        if (onMessage) channel.onmessage = onMessage;
        return channel;
    },
});

const session = await coreApi.session.get();
const home = await engineApi.getHomeFeed();
```

Commands are invoked directly first, then retried as `plugin:delulu-shell|<command>` if the host reports the command as not found. Argument keys are sent in both camelCase and snake_case, and `Channel` arguments are unwrapped to their raw channel object for streaming commands such as torrent stats, stream resolution, and subtitle resolution.

### Android JNI

`src/mobile_jni.rs` exposes two JNI exports on the `com.delulu.mobile.DeluluShellModule` class:

- `nativeInit(cacheDir, dataDir)` — prepares the directories, initializes the Tokio runtime, session store, and bridge, and starts `MobileInProcessRunner` with `port: 0`, `auth_token: None` (the mobile runner uses port `27650` when its configured port is `0`).
- `nativeInvoke(cmd, argsJson)` — runs a command from the mobile subset and returns the JSON envelope described above.

Command coverage over JNI is intentionally narrower than the Tauri handler: it includes session, deep-link handling, local and cloud account operations, profile management, preferences, continue watching, watched history, metadata status, and the home, movies, TV, and details feeds. The `bindings/ipc.ts` transport abstraction maps `@delulu/shell` calls onto these entrypoints for commands in the mobile subset; player commands are not part of it.

## Runtime notes

- **Session storage** — `RuntimeSessionStore` is an async `RwLock<Option<CoreSession>>` with a `Notify`; readers can `get()` or `wait_session(timeout)` (50 ms polling loop).
- **Core serving** — Both runners spawn `core.serve(std::future::pending())`, so the core lives for the lifetime of the shell process.
- **Desktop storage and trust** — `OsKeyringStore` stores a 32-byte hex master key under the `master_key` account (generated if missing) and per-credential entries in the OS keyring on Windows and macOS. Desktop capabilities are `HostCapabilities::ALL`, outbound `allow_private` is `false`, and the desktop runner passes `DELULU_OFFICIAL_PUBKEY` as `LocalAddonTrust::official_pubkey`. `delulu_shell_lib` does not verify local add-on manifests itself: `delulu_core` handles verification, honoring that override only in debug builds and using its compile-time pinned key in release builds.
- **Mobile storage and limits** — `MobileInProcessRunner` sets `HostCapabilities::HTTP_ADDONS_ONLY` (`local_addons: false`), uses a 32-byte `.master_key` file and a plain `.credentials.json` file inside the app sandbox directory, leaves `official_pubkey` unset, and sets outbound `allow_private: true` for local-network HTTP add-ons. Supabase values come from compiled values only.
- **Player coverage** — `MpvEngine` is compiled only on Windows. Every other target gets `NoopPlayerEngine`, which accepts player commands but does not decode, render, or emit events. `delulu_shell_lib` ships no macOS, Linux, iOS, or Android player engine, and the Android JNI subset exposes no `player_*` commands.

## Security Notes

- The core listener is loopback-only; the shell holds the bearer token and profile token in Rust memory and does not expose them to the webview.
- Bridge responses are sanitized recursively (`sanitize_tokens`) and error strings are scrubbed of internal loopback URLs (`scrub_internal_url`).
- Gateway requests carry a timestamp and HMAC-SHA256 signature; the gateway URL and secret are compiled into release builds.
- Desktop secrets use the OS keyring where supported. The mobile sandbox keystore is file-based (`delulu_core`'s API-key vault still encrypts stored keys on top of that master key); rely on the app sandbox for at-rest protection on mobile.
- Deep-link callback buffers hold auth codes in memory for at most 10 minutes and are drained once.
- Local add-on trust is enforced by `delulu_core`, not by this crate. The desktop runner forwards an optional `DELULU_OFFICIAL_PUBKEY` override that `delulu_core` honors only in debug builds; release builds verify against the core's compile-time pinned key. The mobile runner passes no override and disables local add-ons through capabilities.
- `permissions/` contains Tauri v2 permission manifests (`default.toml`, per-command allow/deny files, and the schema). The autogenerated set is partial and still includes two entries (`get_hero_meta`, `get_trailer_video`) that are not registered commands; regenerate it if you rely on plugin permission ACLs.

## Testing

```bash
cargo test
```

The crate contains 18 inline unit tests, all host-independent:

| Module | Tests | Coverage |
| --- | --- | --- |
| `deeplink/mod.rs` | 6 | Auth-callback parsing (query/fragment extraction, triple-slash variant), invalid-scheme and non-auth fallbacks, FIFO callback buffering and draining. |
| `engine/disk_cache.rs` | 4 | Cache root resolution and host override, collision-free filename generation, disk write/read roundtrip (freshness + L1 population). |
| `engine/tmdb.rs` | 3 | TMDB person payload assembly (cast/crew merge, known-for ranking), compile-time gateway URL, compile-time HMAC signature. |
| `presence/manager.rs` | 2 | Playback updates do not block the caller; pausing clears activity without closing the transport and resuming re-sends it. |
| `presence/payload.rs` | 2 | TV activity rendering with poster and logo; signature changes when the poster arrives. |
| `runtime/mobile.rs` | 1 | Mobile capabilities specification (`local_addons: false`). |

Platform-specific paths (`libmpv` on Windows, Android JNI, OS keyring, Tauri command wiring) are not exercised by this unit suite.

## Project Structure

```text
delulu_shell_lib/
├── Cargo.toml                  # Library crate, features, platform dependencies, profiles
├── build.rs                    # Compile-time env injection + Windows libmpv download
├── .env.example                # Tracked template for gateway URL / HMAC secret keys
├── src/                        # Rust library (modules shown above)
├── bindings/                   # @delulu/shell TypeScript client (source)
├── shaders/
│   └── virtual_curve.glsl      # Curved-display shader embedded by the Windows player
├── permissions/                # Tauri v2 permission manifests (partial) + schema
├── mpv-x64/                    # libmpv import library (DLL downloaded on Windows build)
├── package.json                # @delulu/shell package manifest
├── tsconfig.json               # Strict TypeScript config for bindings
├── examples/
│   └── boot_shell.rs           # Boots DesktopInProcessRunner and logs the core session
└── LICENSE                     # GNU General Public License v3.0
```

## Related Projects

- [`delulu_core`](../delulu_core) — embeddable media engine, local HTTP/WS API, add-on platform, and SQLite storage
- `delulu_desktop` — Tauri desktop client
- `delulu_mobile` — mobile client

## Links

- Website: [delusion.tech](https://delusion.tech)
- Organization: [github.com/delulu-org](https://github.com/delulu-org)
- Repository: [github.com/delulu-org/delulu_shell_lib](https://github.com/delulu-org/delulu_shell_lib)

## License

Licensed under the [GNU General Public License v3.0](LICENSE).
