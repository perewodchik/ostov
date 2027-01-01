#!/bin/sh
# Робот без видеокарты: tools/robot.sh hands   или   tools/robot.sh clip=/tmp/к build=0
# Проверки жестов кадров не требуют и идут совсем без картинки, поэтому быстро.
cd "$(dirname "$0")/../game" || exit 1
case "$1" in world=check*|ears*|storm*|plant*|count*|reach*|hands*|make*|chase*|host*|seek*|join*) run="godot --headless" ;; poses=check*|run=check*|fists=check*|fists=bite*|fists=odds*) run="godot --headless --fixed-fps 60" ;; fists=host*|fists=127*|fists=192*) run="godot --headless" ;; fists=*) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot --fixed-fps 60" ;; run=*|effects=*|clip=*) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot --fixed-fps ${FPS:-30}" ;; *) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot" ;; esac
case "$1" in fauna=check*|fauna=host*|fauna=127*|fauna=192*) run="godot --headless" ;; fauna=*) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot --fixed-fps ${FPS:-30}" ;; esac
case "$1" in marks=*) run="godot --headless --fixed-fps 60" ;; world=dash*|flora=check*|critters=check*) run="godot --headless" ;; world=film*) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot --fixed-fps 24" ;; esac
case "$1" in egg=check*|diary=check*|diary=host*|diary=127*) run="godot --headless" ;; esac
# первым шагам нужны живые звери: их включает слово, которое начинается с fauna
case "$1" in first=check*|first=host*|first=127*|tale=check*|games=check*|games=host*|games=127*) run="godot --headless"; set -- "$@" fauna_on=1 ;; first=*|tale=*|games=*) set -- "$@" fauna_on=1 ;; esac
# рождение снимают в живой долине, а проверяют в пустой и с ровным шагом
case "$1" in birth=check*) run="godot --headless --fixed-fps 60" ;; birth=host*|birth=127*|birth=192*) run="godot --headless"; set -- "$@" fauna_on=1 ;; birth=*) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot --fixed-fps ${FPS:-24}"; set -- "$@" fauna_on=1 ;; esac
case "$1" in bumps=look*|bumps=film*) run="xvfb-run -a -s '-screen 0 1920x1080x24' godot --fixed-fps ${FPS:-60}" ;; bumps*) run="godot --headless --fixed-fps ${FPS:-60}" ;; esac
case "$*" in crowd*film=*|crowd*levels=*) ;; crowd*) run="godot --headless" ;; esac
eval "$run --audio-driver Dummy --path . --resolution ${SIZE:-800x450} -- \"\$@\"" 2>&1 | grep --line-buffered -E "кадр|верно|НЕВЕРНО|ИТОГ|хозяин|гость|ERROR|SCRIPT|at:|>>" | grep --line-buffered -vE "leaked|cleanup|_free_rids|XDG|godot-rust"
