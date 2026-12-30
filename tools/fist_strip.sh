#!/bin/sh
# Лента кадров удара: tools/fist_strip.sh картинка.png who=p0 n=0 side=2.6 each=3 plain=1
out=$1; shift; d=$(mktemp -d)
"$(dirname "$0")/robot.sh" "fists=$d" "$@"
montage "$d"/*.jpg -geometry +2+2 -tile "${COLS:-4}x" "$out"; rm -r "$d"
