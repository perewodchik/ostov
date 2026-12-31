#!/bin/sh
# Собирает мост и кладёт его в проект Godot. tools/build.sh quick: быстрая сборка для проб.
mode=${1:-release}
cd "$(dirname "$0")/.." && cargo build --profile $mode -p bridge && mkdir -p game/bin && cp target/$mode/libbridge.so game/bin/
