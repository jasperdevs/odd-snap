#!/usr/bin/env bash
# Starts the packaged OddSnap as somebody new would, uses it and takes pictures of what it shows. For CI, on a machine
# without anybody's files.
#
#   scripts/desktop/try.sh <program> <folder for the pictures>
set -euo pipefail

program=$(realpath "$1")
mkdir -p "$2"
out=$(realpath "$2")
if [ "$(uname)" = Darwin ]; then
    settings="$HOME/Library/Application Support/OddSnap"
    look() { sleep "$2"; screencapture -x "$out/$1.png"; }
else
    settings=${XDG_CONFIG_HOME:-$HOME/.config}/OddSnap
    look() { sleep "$2"; import -window root "$out/$1.png"; }
fi
if [ -e "$settings/settings.json" ]; then
    echo "OddSnap is already in use here: $settings" >&2
    exit 1
fi

run() { "$program" "$@" >> "$out/app.log" 2>&1 & }
stop() { pkill -x OddSnap || true; sleep 2; }
alive() { pgrep -x OddSnap > /dev/null || { echo "OddSnap closed: $1" >&2; cat "$out/app.log" >&2; exit 1; }; }

run
look 1-first-start 12
alive "at the first start"
stop

mkdir -p "$settings"
echo '{"HasCompletedSetup":true,"WriteDiagnosticLogs":true}' > "$settings/settings.json"
run
look 2-started 8
alive "with settings"
run settings
look 3-settings 5
alive "in Settings"
if [ "$(uname)" = Linux ]; then
    xdotool key alt+shift+s
    look 4-overlay 3
    xdotool mousemove 500 300 mousedown 1 mousemove 600 380 mousemove 900 600
    look 5-selecting 1
    xdotool mouseup 1
    look 6-captured 2
fi
run fullscreen
look 7-fullscreen 4
run history
look 8-history 4
run capture
look 9-area 4
alive "while capturing"
stop

cp -R "$settings/logs" "$out/logs" 2>/dev/null || true
echo "Saved:"
find "$HOME/Pictures" -name '*.png' 2>/dev/null | tee "$out/saved.txt"
[ -s "$out/saved.txt" ] || { echo "No picture was saved." >&2; exit 1; }
