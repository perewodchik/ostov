#!/bin/sh
# Собирает мост и кладёт его в проект Godot.
cd "$(dirname "$0")/.." && cargo build --release -p bridge && mkdir -p game/bin && cp target/release/libbridge.so game/bin/
