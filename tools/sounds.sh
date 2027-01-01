#!/bin/sh
# Заново считает те звуки игры, для которых нет записей, и кладёт их в game/sounds. Нужен ffmpeg: кольца хранятся сжатыми.
cd "$(dirname "$0")/.." || exit 1
out=$(mktemp -d) || exit 1
cargo run --release -q -p sound --example bake -- "$out" || exit 1
# Что уже записано вживую (tools/found.py), то не затираем
for w in far dark step_grass step_sand step_stone step_wet step_water hit_body splash swing swing_big wing_feather eat thunder drip; do
	rm -f "$out/$w"_[0-9].wav
done
for w in surf lap wind rain insects night; do rm -f "$out/${w}_ring.wav"; done
mkdir -p game/sounds
for f in "$out"/*_ring.wav; do
	name=$(basename "$f" _ring.wav)
	ffmpeg -v error -y -i "$f" -c:a libvorbis -q:a 5 -bitexact "game/sounds/$name.ogg" && rm "$f"
done
mv "$out"/*.wav game/sounds/ && rmdir "$out"
