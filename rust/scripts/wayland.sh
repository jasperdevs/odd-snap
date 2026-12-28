#!/usr/bin/env bash
# Tries the app on a Wayland desktop that has no screen. Only for GitHub's Linux machines.
#
#   dbus-run-session -- scripts/wayland.sh gnome|kde <program> <folder for pictures>
set -u
desktop=$1
program=$(realpath "$2")
mkdir -p "$3"
pictures=$(realpath "$3")
[ -n "${CI:-}" ] || { echo "This is only for a machine of GitHub."; exit 1; }
XDG_RUNTIME_DIR=$(mktemp -d)
chmod 700 "$XDG_RUNTIME_DIR"
export XDG_RUNTIME_DIR XDG_SESSION_TYPE=wayland LIBGL_ALWAYS_SOFTWARE=1 XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config" XDG_DATA_HOME="$XDG_RUNTIME_DIR/data"
unset DISPLAY
# Whoever asks for the portal starts it, and before there is a desktop it finds nothing. It is asked again later.
pipewire > "$pictures/pipewire.txt" 2>&1 &
wireplumber > "$pictures/wireplumber.txt" 2>&1 &
pipewire-pulse > /dev/null 2>&1 &
sleep 1
if [ "$desktop" = gnome ]; then
    export XDG_CURRENT_DESKTOP=GNOME
    gsettings set org.gnome.shell welcome-dialog-last-shown-version 999 || true
    # The unsafe mode is only for the pictures that this script takes from outside.
    gnome-shell --headless --unsafe-mode --virtual-monitor 1600x1000 > "$pictures/desktop.txt" 2>&1 &
else
    export XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=wayland
    # Otherwise only programs from the list of apps may take pictures. The test version is in no list.
    export KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1
    kwin_wayland --virtual --width 1600 --height 1000 --xwayland --socket wayland-0 > "$pictures/desktop.txt" 2>&1 &
fi
for _ in $(seq 60); do
    socket=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -name 'wayland-?' | head -1)
    [ -n "$socket" ] && break
    sleep 0.5
done
[ -n "$socket" ] || { echo "FAIL the desktop did not start"; tail -40 "$pictures/desktop.txt"; exit 1; }
WAYLAND_DISPLAY=$(basename "$socket")
export WAYLAND_DISPLAY
sleep 4
# The programs of X have a screen of their own in it.
DISPLAY=$(find /tmp/.X11-unix -name 'X*' -newer "$XDG_RUNTIME_DIR/config" 2>/dev/null | sed 's/.*X/:/' | sort | tail -1)
export DISPLAY=${DISPLAY:-:0}
xauthority=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 \( -name '.mutter-Xwaylandauth*' -o -name 'xauth_*' \) | head -1)
[ -n "$xauthority" ] && export XAUTHORITY=$xauthority
echo "$desktop is there: $WAYLAND_DISPLAY and $DISPLAY"
if [ "$desktop" = kde ]; then plasmashell > "$pictures/panel.txt" 2>&1 & fi
dbus-update-activation-environment --all
pkill -f 'libexec/xdg-desktop-portal|xdg-permission-store|xdg-document-portal'
sleep 6

look() {
    sleep "$2"
    if [ "$desktop" = gnome ]; then
        gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot \
            --method org.gnome.Shell.Screenshot.Screenshot true false "$pictures/$1.png" > /dev/null || echo "no picture of $1"
    else
        spectacle --background --fullscreen --nonotify --output "$pictures/$1.png" > /dev/null 2>&1 || echo "no picture of $1"
    fi
}
# What somebody answers once when GNOME asks.
allow() {
    gdbus call --session --dest org.freedesktop.impl.portal.PermissionStore --object-path /org/freedesktop/impl/portal/PermissionStore \
        --method org.freedesktop.impl.portal.PermissionStore.SetPermission screenshot true screenshot "$1" "['yes']" > /dev/null || true
}

if [ "$desktop" = gnome ]; then
    # At the start it shows all windows small.
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.gnome.Shell.Eval 'Main.overview.hide()' > /dev/null
fi
look 0-desktop 2
data="$XDG_CONFIG_HOME/OddSnap Rust test"
mkdir -p "$data"
echo '{"HasCompletedSetup":true,"WriteDiagnosticLogs":true}' > "$data/settings.json"
failed=0
"$program" > "$pictures/output.txt" 2>&1 &
app=$!
look 1-started 6
"$program" settings; look 2-settings 5
"$program" capture; look 3-question 4
allow ''
allow com.jasperdevs.oddsnap
allow com.jasperdevs.OddSnap
"$program" fullscreen; look 4-whole-screen 4
"$program" capture; look 5-capture 4
kill -0 $app 2> /dev/null || { echo "FAIL the app ended"; failed=1; }
grep -h 'perf\.\|WARN\|ERROR' "$data"/logs/*.log
cat "$pictures/output.txt"
find "$data" -name '*.png' | grep . || { echo "FAIL no picture was saved"; failed=1; }
kill $app 2> /dev/null
sleep 1
scripts=$(dirname "$0")
"$scripts/within.sh" 300 cargo run --locked -p oddsnap-desktop --example system_check -- "$pictures/system" || failed=1
exit $failed
