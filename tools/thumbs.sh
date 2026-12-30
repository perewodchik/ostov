#!/bin/sh
# Снимает картинки частей для лотка. Пример: tools/thumbs.sh out=/tmp/к only=0,4   или без всего: переснять все.
cd "$(dirname "$0")/../game" || exit 1
one() { xvfb-run -a -s "-screen 0 640x480x24" godot --audio-driver Dummy --path . -s res://dev/bake.gd -- "$@" 2>&1 | grep -E "ERROR|SCRIPT|картин" | grep -vE "leaked|cleanup|_free_rids|XDG"; }
if [ "$1" ]; then one "$@"; else
	one more=1 & one only=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15 & one only=16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31 & one only=32,33,34,35,36,37,38,39,40,41,42,43,44,45,46; wait
fi
