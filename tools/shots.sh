#!/bin/sh
# Снимает кадры робота без видеокарты. Пример:
#   tools/shots.sh /tmp/кадры seeds=0,3 views=side,front tones=0,1
#   tools/shots.sh /tmp/кадры group=/tmp/кадры/общий.png who=p1,p0,p2
out=$1; shift; mkdir -p "$out"
case "$1" in group=*) ;; *) set -- "shots=$out" "$@" ;; esac
cd "$(dirname "$0")/../game" || exit 1
xvfb-run -a -s "-screen 0 1920x1080x24" godot --audio-driver Dummy --path . --resolution "${SIZE:-960x540}" -- "$@" 2>&1 | grep -E "кадр|верно|НЕВЕРНО|ИТОГ|ERROR|SCRIPT|at:" | grep -vE "leaked|cleanup|_free_rids|XDG|godot-rust"
