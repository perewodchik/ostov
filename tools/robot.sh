#!/bin/sh
# Робот без видеокарты: tools/robot.sh hands   или   tools/robot.sh clip=/tmp/к build=0
# Проверки жестов кадров не требуют и идут совсем без картинки, поэтому быстро.
cd "$(dirname "$0")/../game" || exit 1
case "$1" in hands*|make*|host*|seek*|join*) run="godot --headless" ;; *) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot" ;; esac
eval "$run --audio-driver Dummy --path . --resolution ${SIZE:-800x450} -- \"\$@\"" 2>&1 | grep --line-buffered -E "кадр|верно|НЕВЕРНО|ИТОГ|хозяин|гость|ERROR|SCRIPT|at:|>>" | grep --line-buffered -vE "leaked|cleanup|_free_rids|XDG|godot-rust"
