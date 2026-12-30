#!/bin/sh
# Снимает кадры робота без видеокарты. Пример:
#   tools/shots.sh /tmp/кадры seeds=0,3 views=side,front tones=0,1
out=$1; shift; mkdir -p "$out"
cd "$(dirname "$0")/../game" || exit 1
xvfb-run -a -s "-screen 0 1600x900x24" godot --audio-driver Dummy --path . --resolution "${SIZE:-960x540}" -- "shots=$out" "$@" 2>&1 | grep -E "кадр|ERROR|SCRIPT|at:" | grep -vE "leaked|cleanup|_free_rids|XDG|godot-rust"
