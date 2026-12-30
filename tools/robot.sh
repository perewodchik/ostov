#!/bin/sh
# Запускает робота без видеокарты: tools/robot.sh hands   или   tools/robot.sh clip=/tmp/к build=0
cd "$(dirname "$0")/../game" || exit 1
xvfb-run -a -s "-screen 0 1920x1080x24" godot --audio-driver Dummy --path . --resolution "${SIZE:-800x450}" -- "$@" 2>&1 | grep --line-buffered -E "кадр|верно|НЕВЕРНО|ИТОГ|хозяин|гость|ERROR|SCRIPT|at:" | grep --line-buffered -vE "leaked|cleanup|_free_rids|XDG|godot-rust"
