#!/usr/bin/env bash
# Goes from the real 0.11.4 to this version and back on Linux or macOS, with settings and history. Only for GitHub's
# machines: it puts OddSnap in place and opens windows.
#
#   rust/scripts/update.sh <folder with the packages of pack.sh> <linux-x64|linux-arm64|osx-arm64|osx-x64> <version> <folder for pictures>
set -euo pipefail
[ -n "${CI:-}" ] || { echo "This is only for a machine of GitHub." >&2; exit 1; }
packages=$(cd "$1" && pwd) rid=$2 version=$3 old=0.11.4
mkdir -p "$4"
out=$(cd "$4" && pwd)
work=$(mktemp -d)
processor=${rid#*-}
from=https://github.com/jasperdevs/odd-snap/releases/download/v$old
new=$packages/OddSnap-Update-$version-$rid-full.nupkg
history="$HOME/Pictures/OddSnap History/history.db"

if [ "$(uname)" = Darwin ]; then
    data="$HOME/Library/Application Support/OddSnap"
    bundle=/Applications/OddSnap.app
    program=$bundle/Contents/MacOS/OddSnap
    entry=$HOME/Library/LaunchAgents/com.jasperdevs.oddsnap.plist
    curl -fsSL --retry 3 "$from/App-OddSnap-Mac-$processor.dmg" -o "$work/old.dmg"
    hdiutil attach "$work/old.dmg" -nobrowse -mountpoint "$work/image" > /dev/null
    [ ! -e $bundle ] || { echo "OddSnap is already there." >&2; exit 1; }
    cp -R "$work/image/OddSnap.app" /Applications/
    hdiutil detach "$work/image" > /dev/null
    look() { sleep "$2"; screencapture -x "$out/$1.png"; }
    about() { cat $bundle/Contents/MacOS/sq.version; }
    apply() { $bundle/Contents/MacOS/UpdateMac apply --norestart --package "$1"; }
else
    data=${XDG_CONFIG_HOME:-$HOME/.config}/OddSnap
    program=$work/place/OddSnap.AppImage
    entry=${XDG_CONFIG_HOME:-$HOME/.config}/autostart/com.jasperdevs.oddsnap.desktop
    mkdir "$work/place"
    curl -fsSL --retry 3 "$from/App-OddSnap-Linux-$processor.AppImage" -o "$program"
    chmod +x "$program"
    # Unpacked, because there is no FUSE. Every start uses the same folder, so none may delete it at its end.
    export APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1
    look() { sleep "$2"; import -window root "$out/$1.png"; }
    unpack() { rm -rf "$work/squashfs-root"; (cd "$work" && "$program" --appimage-extract > /dev/null); }
    about() { unpack; cat "$work/squashfs-root/usr/bin/sq.version"; }
    apply() { unpack; APPIMAGE=$program "$work/squashfs-root/usr/bin/UpdateNix" apply --norestart --package "$1"; }
fi
[ ! -e "$data" ] || { echo "OddSnap is already in use here: $data" >&2; exit 1; }

run() { "$program" "$@" >> "$out/app.log" 2>&1 & }
stop() { pkill -x OddSnap || true; pkill -x oddsnap-app || true; sleep 2; }
fail() { echo "FAIL $1" >&2; look failed 0 || true; tail -50 "$out/app.log" >&2; tail -n 50 "$data"/logs/*.log >&2 || true; exit 1; }
runs() { pgrep -x OddSnap > /dev/null || pgrep -x oddsnap-app > /dev/null || fail "It closed $1."; }
captures() { python3 -c 'import sqlite3, sys; print(sqlite3.connect(sys.argv[1]).execute("select count(*) from history_entries").fetchone()[0])' "$history" 2>/dev/null || echo 0; }
is() { about | grep -qF "<version>$1</version>" || fail "This is not $1."; echo "This is $1."; }
capture() {
    before=$(captures)
    run fullscreen
    # A slow machine needs a while to unpack and start the second one.
    for _ in $(seq 20); do
        sleep 1
        after=$(captures)
        [ "$after" -le "$before" ] || break
    done
    look "$1" 1
    echo "Captures in history ($1): $before -> $after"
    # The Macs of GitHub may not allow pictures of the screen to a program that is new to them.
    [ "$after" -gt "$before" ] || { [ "$(uname)" = Darwin ] && echo "-    no capture ($1): see the picture"; } || fail "The capture is not in the history ($1)."
}
same() {
    python3 - "$data/settings.json" <<'PY' || fail "The settings are other ones $1."
import json, sys
now = json.load(open(sys.argv[1], encoding='utf-8-sig'))
chosen = dict(InterfaceLanguage='de', ToastDurationSeconds=7, FileNameTemplate='try-{year}-{rand}', SoundVolume=35, DisableAnimations=True)
wrong = {name: now.get(name) for name in chosen if now.get(name) != chosen[name]}
print(wrong or 'The settings are the same.')
sys.exit(bool(wrong))
PY
}

mkdir -p "$data"
echo '{"HasCompletedSetup":true,"WriteDiagnosticLogs":true,"StartWithWindows":true,"InterfaceLanguage":"de","ToastDurationSeconds":7,"FileNameTemplate":"try-{year}-{rand}","SoundVolume":35,"DisableAnimations":true}' > "$data/settings.json"
curl -fsSL --retry 3 "$from/OddSnap-Update-$old-$rid-full.nupkg" -o "$work/old-full.nupkg"

echo "--- The real $old"
is $old
run; sleep 12; runs "as $old"
capture update-1-old
same "in $old"
stop

echo "--- To $version"
apply "$new"
is "$version"
run; sleep 8; runs "as $version"
same "after the update"
[ -s "$entry" ] || fail "It does not start with the system any more."
cat "$entry"
run history; look update-2-history 5
capture update-3-new
runs "after a capture"
stop

echo "--- Back to $old"
apply "$work/old-full.nupkg"
is $old
run; sleep 12; runs "as $old again"
same "after going back"
run history; look update-4-history-back 6
capture update-5-back
stop
cp -R "$data/logs" "$out/logs" 2>/dev/null || true
echo "Everything worked."
