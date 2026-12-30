#!/bin/sh
# Замер лепки по этапам: tools/time.sh fluff|scales|long
cd "$(dirname "$0")/../game" || exit 1
xvfb-run -a -s "-screen 0 1280x720x24" godot --audio-driver Dummy --path . --resolution 64x64 -s res://dev/time.gd -- "$@" 2>&1 | grep -E "мс|^$|:|ERROR" | grep -vE "Godot Engine|Vulkan|leaked|at:|XDG|cleanup|WARN"
