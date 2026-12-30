#!/bin/sh
# Лента кадров пробежки: tools/run_strip.sh картинка.png who=p0 side=1.57 turn=3.14 from=2.2 till=3 each=3
out=$1; shift; d=$(mktemp -d)
"$(dirname "$0")/robot.sh" "run=$d" "$@"
montage "$d"/*.jpg -geometry +2+2 -tile "${COLS:-3}x" "$out"; rm -r "$d"
