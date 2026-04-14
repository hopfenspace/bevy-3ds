# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

bevy-3ds is a Rust project that runs the Bevy game engine on the Nintendo 3DS using ctru-rs and citro3d-rs. It targets `armv6k-nintendo-3ds` via devkitARM and uses `cargo-3ds` as the build tool.

## Prerequisites

- **devkitPro** toolchain installed at `/opt/devkitpro` with devkitARM
- **cargo-3ds**: `cargo install cargo-3ds`
- **Rust nightly** toolchain (enforced by `rust-toolchain.toml`)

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

The app initializes ctru services (Apt, Hid, Gfx, RomFS), sets up citro3d for GPU rendering on the top screen, and uses the bottom screen as a debug console. The main loop calls `app.update()` each frame, then renders via citro3d outside of Bevy.

### Bevy Integration

Bevy is used with `default-features = false` — most default plugins (rendering, windowing, audio, asset loading) are incompatible with the 3DS. The following plugins are added manually:

- `TaskPoolPlugin` (runs in single-threaded mode since `multi_threaded` feature is off)
- `FrameCountPlugin`
- `TimePlugin`
- `ScheduleRunnerPlugin::run_once()` (the game loop is driven manually, not by Bevy's runner)

Custom 3DS plugins:
- `Render3dsPlugin` — sets up GPU resources (shader, VBO, attributes) via citro3d as a NonSend resource
- `Input3dsPlugin` — bridges ctru `Hid` (stored as NonSend resource) to Bevy's `ButtonInput<Button3ds>` and `CirclePad`
- `DebugInputPlugin` — prints input and FPS to bottom screen console
- `Audio3dsPlugin` — audio playback via NDSP service with one-shot and streaming PCM support

### Key Platform Workarounds

**`bevy_platform::time::Instant` fallback**: Bevy without the `std` feature uses a fallback `Instant` that has no built-in timer for ARM (only x86/x86_64/aarch64). We bridge it to `std::time::Instant` via `Instant::set_elapsed()` at startup. This must happen before any Bevy time types are created.

**No `bevy/std` feature**: Enabling `bevy`'s `std` feature pulls in `bevy_color` → `wgpu-types` → `web-sys` which causes `js-sys` version conflicts. Keep `default-features = false`.

**Panic handler**: A custom panic hook prints to the bottom screen console and sleeps 30s so the message can be read before the app exits.

### Audio Asset Preparation

Audio files must be raw PCM16LE for the NDSP service. Convert with ffmpeg:

```sh
ffmpeg -y -i romfs/SkyRuins.ogg -f s16le -acodec pcm_s16le -ar 44100 -ac 1 romfs/SkyRuins.pcm
```

Adjust `-ar` (sample rate) and `-ac` (channels: 1=mono, 2=stereo) as needed. The sample rate and stereo flag must match the `StreamingAudio` component settings.

### Performance Notes

- `println!` to the 3DS console is very slow — avoid per-frame prints. The FPS counter in `DebugInputPlugin` only updates once per second.
- Audio streaming reads PCM data from RomFS via `std::fs::File` — this can cause frame drops if buffers are too small or reads happen too frequently.
- The 3DS has 2 CPU cores. The main thread runs on core 0. To use core 1, call `apt.set_app_cpu_time_limit()` first.
- Stack size is 2MB (ctru-rs `big-stack` feature, enabled by default).

### Module Overview

- `src/main.rs` — app setup, citro3d init, main loop
- `src/render.rs` — GPU resource setup (shader compilation, VBO, vertex attributes)
- `src/input.rs` — 3DS input → Bevy input bridging
- `src/debug_input.rs` — debug printing (input events, FPS)
- `src/audio.rs` — NDSP audio: one-shot `AudioSource` and streaming `StreamingAudio` components
