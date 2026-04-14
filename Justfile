#!/usr/bin/env just --justfile

export DEVKITPRO := "/opt/devkitpro"
export DEVKITARM := DEVKITPRO / "devkitARM"
export PATH := DEVKITARM / "bin" + ":" + env("PATH")

build:
    cargo 3ds build

release:
    cargo 3ds build --release

run:
    cargo 3ds run --release

fmt:
    cargo +nightly fmt

lint:
    cargo 3ds clippy
