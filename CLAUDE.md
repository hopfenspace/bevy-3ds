# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

bevy-3ds is a Rust project that runs the Bevy game engine on the Nintendo 3DS using ctru-rs and citro2d. It targets `armv6k-nintendo-3ds` via devkitARM and uses `cargo-3ds` as the build tool.

## Prerequisites

- **devkitPro** toolchain installed at `/opt/devkitpro` with devkitARM
- **cargo-3ds**: `cargo install cargo-3ds`
- **Rust nightly** toolchain (pinned in `rust-toolchain.toml` to `nightly-2026-03-01`)

## Build Commands

All commands require the devkitPro environment. Use `just` (which sets up env vars) or set `DEVKITPRO` and `DEVKITARM` manually.

- `just build` — build for 3DS (debug)
- `just release` — build for 3DS (release)
- `just run` — build and run on 3DS/emulator via cargo-3ds (release mode)
- `just lint` — run clippy for the 3DS target
- `just fmt` — format all rust files

Direct cargo equivalents: `cargo 3ds build`, `cargo 3ds clippy`, etc.

## Architecture

### Main Loop (`src/main.rs`)

The app initializes ctru services (Apt, Hid, Gfx, RomFS), then calls `C2d::init()` and creates a screen render target. The main loop calls `app.update()` each frame, then drives rendering via `c2d.draw_with_clear(...)` using `BevyWorld` (a citro2d `Drawable` that runs a Bevy system to draw all entities). The bottom screen is used as a debug console.

The `Hid` service and `TextureStorage` are inserted as NonSend resources before the first `app.update()`.

### Bevy Integration

Bevy is used with `default-features = false` — most default plugins are incompatible with the 3DS. Plugins added manually:

- `TaskPoolPlugin` (single-threaded; `multi_threaded` feature is off)
- `FrameCountPlugin`, `TimePlugin`
- `ScheduleRunnerPlugin::run_once()` (the game loop is driven by the main loop, not Bevy's runner)

Custom 3DS plugins:
- `Input3dsPlugin` — bridges ctru `Hid` to Bevy's `ButtonInput<Button3ds>`, `CirclePad`, and `CStick`; sets `ExitRequested` when START is held
- `DebugInputPlugin` — prints button events and FPS to bottom screen console
- `Audio3dsPlugin` — audio via NDSP: `AudioSource` (fully buffered) and `StreamingAudio` (double-buffered streaming from raw PCM file); playback triggered by attaching `PlayAudio` marker component

### Rendering (`src/render.rs`)

Rendering uses the `citro2d` crate (from the `hopfenspace/rust-3ds` fork, not the official rust3ds org). The `Render3dsPlugin` from earlier commits no longer exists — rendering is handled directly in the main loop via `BevyWorld`.

Two renderable components:
- `Sprite` — textured quad; requires `TextureHandle` (from `TextureStorage`) and `Transform`
- `ColorRect` — solid-colored rectangle; requires `Transform`

`TextureStorage` is a NonSend resource managing `citro2d::texture::Texture` instances. PNG files are loaded via the `image` crate. Entities are sorted by `Transform::translation.z` before drawing (lower z = drawn first = further back).

Coordinate system: screen space, origin at top-left corner of the top screen (400×240). The z field is depth ordering only, not a true 3D axis.

### Key Platform Workarounds

**`bevy_platform::time::Instant` fallback**: Bevy without the `std` feature has no timer on ARM. We bridge it to `std::time::Instant` via `Instant::set_elapsed()` at startup — must happen before any Bevy time types are created.

**No `bevy/std` feature**: Enabling it pulls in `bevy_color` → `wgpu-types` → `web-sys` → `js-sys` version conflicts. Keep `default-features = false`.

**`allocator_api` nightly feature**: Required for `ctru::linear::LinearAllocator` used in audio buffers (`Vec<u8, LinearAllocator>`).

**Panic handler**: Prints to bottom screen console and sleeps 30s so the message can be read before exit.

### RomFS

Assets are bundled into the `.3dsx` from the `romfs/` directory (configured in `Cargo.toml` under `[package.metadata.cargo-3ds]`). Access files at runtime with `romfs:/filename`. The `ctru::services::romfs::RomFS` service must be initialized first.

### Audio Asset Preparation

`StreamingAudio` reads raw PCM16LE files. Convert with ffmpeg:

```sh
ffmpeg -y -i romfs/SkyRuins.ogg -f s16le -acodec pcm_s16le -ar 44100 -ac 1 romfs/SkyRuins.pcm
```

The sample rate and stereo flag must match the `StreamingAudio` component settings. The `lewton` dependency in `Cargo.toml` is a leftover and not currently used.

### Performance Notes

- `println!` to the 3DS console is very slow — avoid per-frame prints.
- Audio streaming reads PCM data from RomFS per frame — frame drops possible if buffers are too small.
- The 3DS has 2 CPU cores; main thread runs on core 0. To use core 1: `apt.set_app_cpu_time_limit()`.
- Stack size is 2MB (ctru-rs `big-stack` feature, enabled by default).