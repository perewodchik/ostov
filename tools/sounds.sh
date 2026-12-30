#!/bin/sh
# Заново считает все звуки игры и кладёт их в game/sounds. Нужен ffmpeg: кольца хранятся сжатыми.
cd "$(dirname "$0")/.." || exit 1
out=$(mktemp -d) || exit 1
cargo run --release -q -p sound --example bake -- "$out" || exit 1
mkdir -p game/sounds
for f in "$out"/*_ring.wav; do
	name=$(basename "$f" _ring.wav)
	ffmpeg -v error -y -i "$f" -c:a libvorbis -q:a 5 -bitexact "game/sounds/$name.ogg" && rm "$f"
done
mv "$out"/*.wav game/sounds/ && rmdir "$out"
