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
# Otherwise the desktop goes on, and GitHub waits for it.
trap 'kill $(jobs -p) 2> /dev/null' EXIT
# Whoever asks for the portal starts it, and before there is a desktop it finds nothing. It is asked again later.
pipewire > "$pictures/pipewire.txt" 2>&1 &
for _ in $(seq 50); do [ -S "$XDG_RUNTIME_DIR/pipewire-0" ] && break; sleep 0.1; done
wireplumber > "$pictures/wireplumber.txt" 2>&1 &
pipewire-pulse > /dev/null 2>&1 &
sleep 1
if [ "$desktop" = gnome ]; then
    export XDG_CURRENT_DESKTOP=GNOME
    # The pointer comes from the corner that opens the overview.
    gsettings set org.gnome.desktop.interface enable-hot-corners false || true
    gsettings set org.gnome.shell welcome-dialog-last-shown-version 999 || true
    # The unsafe mode is only for the pictures that this script takes from outside.
    gnome-shell --headless --unsafe-mode --virtual-monitor 1600x1000 > "$pictures/desktop.txt" 2>&1 &
else
    export XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=wayland
    # Otherwise only programs from the list of apps may take pictures. The test version is in no list.
    export KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KWIN_WAYLAND_NO_PERMISSION_CHECKS=1
    # Without a graphics card it draws in a way that gives no pictures. This one is made up.
    sudo modprobe vgem && sleep 1 && sudo chmod a+rw /dev/dri/* && ls /dev/dri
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
if [ "$desktop" = kde ]; then
    # The clicks and keys of this script. KDE has this for machines that nobody sits at.
    gdbus call --session --dest org.freedesktop.impl.portal.PermissionStore --object-path /org/freedesktop/impl/portal/PermissionStore \
        --method org.freedesktop.impl.portal.PermissionStore.Set kde-authorized true remote-desktop "{'': ['yes']}" "<''>"
fi

here=$(dirname "$(realpath "$0")")
look() {
    sleep "$2"
    timeout 20 "$here/desktop.py" picture "$pictures/$1.png" || echo "no picture of $1"
}
drag() { timeout 20 "$here/desktop.py" drag "$@"; }
escape() { timeout 20 "$here/desktop.py" keys 1; sleep 1; }
# Alt+Shift+S
shortcut() { timeout 20 "$here/desktop.py" keys 56 42 31; }

gsettings set org.gnome.desktop.interface toolkit-accessibility true || true
if [ "$desktop" = gnome ]; then
    # At the start it shows all windows small.
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.gnome.Shell.Eval 'Main.overview.hide()' > /dev/null
fi
look 0-desktop 2
# The desktop only knows a program that is in its list, and outside of the build folder it is like an installed one.
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_RUNTIME_DIR/app"
cp "$program" "$XDG_RUNTIME_DIR/app/oddsnap"
program="$XDG_RUNTIME_DIR/app/oddsnap"
printf '[Desktop Entry]\nType=Application\nName=OddSnap\nExec="%s"\nIcon=com.jasperdevs.oddsnap\n' "$program" > "$XDG_DATA_HOME/applications/com.jasperdevs.oddsnap.desktop"
data="$XDG_CONFIG_HOME/OddSnap Rust test"
mkdir -p "$data"
echo '{"HasCompletedSetup":true,"WriteDiagnosticLogs":true,"AdjustRecordingArea":false,"RecordingCountdownSeconds":0}' > "$data/settings.json"
failed=0
# What the portal really says.
dbus-monitor --session "interface='org.freedesktop.portal.Request'" "interface='org.freedesktop.portal.ScreenCast'" "interface='org.freedesktop.portal.Session'" "type='error'" > "$pictures/portal.txt" 2>&1 &
"$program" > "$pictures/output.txt" 2>&1 &
app=$!
look 1-started 6
# GNOME asks once whether the shortcuts are fine.
timeout 30 "$here/desktop.py" push Add
"$program" settings; look 2-settings 5
"$program" capture; look 3-question 4
timeout 20 "$here/desktop.py" names > "$pictures/3-question.txt" 2>&1
# Its own window comes first, and then the question of GNOME.
timeout 30 "$here/desktop.py" push Next; sleep 3
timeout 30 "$here/desktop.py" push Allow; look 4-allowed 4
escape
"$program" fullscreen; look 5-whole-screen 4
sleep 5
if [ "$desktop" = kde ]; then
    echo "KDE knows these shortcuts:"
    gdbus call --session --dest org.kde.kglobalaccel --object-path /kglobalaccel --method org.kde.KGlobalAccel.allActionsForComponent "['oddsnap', '', '', '']" | cut -c1-600
fi
shortcut; look 6-capture 4
drag 300 250 900 650; look 7-captured 3
sleep 6
"$program" record; look 8-share 6
timeout 20 "$here/desktop.py" names > "$pictures/8-share.txt" 2>&1
timeout 15 "$here/desktop.py" answer 10
look 9-choosing 1
drag 300 250 900 650; look 9-recording 5
"$program" record; look 10-recorded 6
kill -0 $app 2> /dev/null || { echo "FAIL the app ended"; failed=1; }
echo "PipeWire has:"; pw-cli ls Node 2>&1 | grep 'node.name\|media.class' | head -20
gst-inspect-1.0 --exists pipewiresrc || echo "GStreamer has no part for PipeWire"
grep -h -A3 'perf\.\|WARN\|ERROR' "$data"/logs/*.log
cat "$pictures/output.txt"
echo "The portal said:"; grep -A45 'member=Response' "$pictures/portal.txt" | tail -120
for kind in png mp4; do find "$HOME" "$data" -name "*.$kind" -newer "$XDG_DATA_HOME/applications/com.jasperdevs.oddsnap.desktop" -size +0 2> /dev/null | grep -v "/work/" | grep . || { echo "FAIL no $kind was saved"; failed=1; }; done
kill $app 2> /dev/null
for _ in $(seq 40); do kill -0 $app 2> /dev/null || break; sleep 0.25; done
if kill -0 $app 2> /dev/null; then
    echo "FAIL the app does not end"; failed=1
    sudo gdb -p $app -batch -ex 'thread apply 1 backtrace 60' -ex 'thread apply all backtrace 12' > "$pictures/hangs.txt" 2>&1
    grep -A60 '^Thread 1 ' "$pictures/hangs.txt" | head -70
    kill -9 $app
fi
[ "$desktop" = gnome ] && gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.gnome.Shell.Eval 'Main.overview.hide()' > /dev/null
sleep 1
timeout 250 "$here/desktop.py" answer 240 > "$pictures/answers.txt" 2>&1 &
"$here/within.sh" 230 cargo run --locked -p oddsnap-desktop --example system_check -- "$pictures/system" || failed=1
exit $failed
