#!/usr/bin/env python3
"""Does what somebody at a Wayland desktop would do, and takes pictures of it. Only for GitHub's machines.

desktop.py picture <file.png>       of the whole desktop
desktop.py click <x> <y>            and drag <x> <y> <x> <y>, only on GNOME
desktop.py keys <code>...            pressed together, as Linux counts them, only on GNOME
desktop.py push <name>...           the first button with one of these names, in any program
desktop.py names                    everything that can be read on the screen
desktop.py answer <seconds>         shares the first monitor whenever the desktop asks
"""
import os
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

if not os.environ.get("CI"):
    sys.exit("This is only for a machine of GitHub.")
KDE = "KDE" in os.environ.get("XDG_CURRENT_DESKTOP", "")
bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(service, path, interface, method, what=None, files=None):
    return bus.call_with_unix_fd_list_sync(service, path, interface, method, what, None, Gio.DBusCallFlags.NONE, 15000, files)[0]


def picture(file):
    if not KDE:
        name = "org.gnome.Shell.Screenshot"
        call(name, "/org/gnome/Shell/Screenshot", name, "Screenshot", GLib.Variant("(bbs)", (True, False, os.path.abspath(file))))
        return
    import threading
    from PIL import Image

    read, write = os.pipe()
    parts = []

    def collect():
        while part := os.read(read, 1 << 20):
            parts.append(part)

    reader = threading.Thread(target=collect)
    reader.start()
    name = "org.kde.KWin.ScreenShot2"
    try:
        about = call("org.kde.KWin", "/org/kde/KWin/ScreenShot2", name, "CaptureWorkspace", GLib.Variant("(a{sv}h)", ({}, 0)), Gio.UnixFDList.new_from_array([write])).unpack()[0]
    finally:
        # The list has a copy of its own, which goes when it does.
        try:
            os.close(write)
        except OSError:
            pass
    reader.join(5)
    Image.frombuffer("RGBA", (about["width"], about["height"]), b"".join(parts), "raw", "BGRA", about["stride"], 1).convert("RGB").save(file)


class Pointer:
    """The remote control of GNOME. It ends with this program."""

    NAME = "org.gnome.Mutter.RemoteDesktop"

    def __init__(self):
        self.path = call(self.NAME, "/org/gnome/Mutter/RemoteDesktop", self.NAME, "CreateSession").unpack()[0]
        self.do("Start")
        time.sleep(0.5)

    def do(self, method, kind=None, *what):
        call(self.NAME, self.path, self.NAME + ".Session", method, GLib.Variant(kind, what) if kind else None)

    def move(self, x, y):
        self.do("NotifyPointerMotionRelative", "(dd)", -9000.0, -9000.0)
        time.sleep(0.05)
        self.do("NotifyPointerMotionRelative", "(dd)", float(x), float(y))
        time.sleep(0.15)

    def button(self, is_down):
        self.do("NotifyPointerButton", "(ib)", 0x110, is_down)
        time.sleep(0.15)


class PointerOfKde(Pointer):
    """The same through the portal, which wayland.sh allows to everyone here. It answers later, so this waits a little."""

    SERVICE, PATH = "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop"

    def __init__(self):
        token = f"steps{os.getpid()}_{time.monotonic_ns()}"
        self.ask("CreateSession", "(a{sv})", {"session_handle_token": GLib.Variant("s", token)})
        self.path = f"{self.PATH}/session/{bus.get_unique_name()[1:].replace('.', '_')}/{token}"
        self.ask("SelectDevices", "(oa{sv})", self.path, {"types": GLib.Variant("u", 3)})
        self.ask("Start", "(osa{sv})", self.path, "", {})
        time.sleep(0.5)

    def ask(self, method, kind, *what):
        call(self.SERVICE, self.PATH, "org.freedesktop.portal.RemoteDesktop", method, GLib.Variant(kind, what))
        time.sleep(0.3)

    def do(self, method, kind=None, *what):
        method = {"NotifyPointerMotionRelative": "NotifyPointerMotion"}.get(method, method)
        code = "(oa{sv}dd)" if "Motion" in method else "(oa{sv}iu)"
        what = [int(one) for one in what] if code.endswith("iu)") else what
        call(self.SERVICE, self.PATH, "org.freedesktop.portal.RemoteDesktop", method, GLib.Variant(code, (self.path, {}, *what)))


def new_pointer():
    return PointerOfKde() if KDE else Pointer()


def everything():
    Atspi.init()
    # One that is busy must not hold up the others.
    Atspi.set_timeout(700, 1500)
    desktop = Atspi.get_desktop(0)

    def below(one, depth):
        try:
            name, role = one.get_name() or "", one.get_role_name()
            yield one, name, role, depth
            count = min(one.get_child_count(), 300)
        except GLib.Error:
            return
        for index in range(count):
            try:
                child = one.get_child_at_index(index)
            except GLib.Error:
                continue
            if child and depth < 40:
                yield from below(child, depth + 1)

    for index in range(desktop.get_child_count()):
        program = desktop.get_child_at_index(index)
        if program:
            yield from below(program, 0)


def push(names, roles=("button", "push button", "toggle button")):
    for name in names:
        for one, found, role, _ in everything():
            if found != name or role not in roles:
                continue
            try:
                if not one.get_state_set().contains(Atspi.StateType.SENSITIVE):
                    continue
                if one.get_action_iface() and one.get_n_actions() and one.do_action(0):
                    print(f"pushed {name}")
                    return True
                # The buttons of GNOME's own shell can only be clicked. What it says about their place is right.
                place = one.get_extents(Atspi.CoordType.SCREEN)
                if not KDE and place.width > 0 and place.x + place.y > 0:
                    pointer = Pointer()
                    pointer.move(place.x + place.width / 2, place.y + place.height / 2)
                    pointer.button(True)
                    pointer.button(False)
                    print(f"clicked {name} at {place.x} {place.y}, {place.width} x {place.height}")
                    return True
                print(f"{name} cannot be pushed")
            except GLib.Error as error:
                print(f"{name}: {error}")
    return False


def answer(seconds):
    end = time.time() + seconds
    while time.time() < end:
        if not push(["Share", "Allow"]):
            # A monitor has to be chosen first.
            for one, name, role, _ in list(everything()):
                is_monitor = any(part in name for part in ("Meta-0", "Virtual", "Entire Screen", "Full Workspace", "MetaVendor", "Built-in"))
                if is_monitor and role in ("list item", "toggle button", "check box", "button", "push button", "radio button"):
                    states = one.get_state_set()
                    is_chosen = any(states.contains(state) for state in (Atspi.StateType.CHECKED, Atspi.StateType.PRESSED, Atspi.StateType.SELECTED))
                    if not is_chosen and one.get_action_iface() and one.get_n_actions():
                        if KDE:
                            # Its window only believes a real click, and does not say where it is. It is in the middle.
                            pointer = new_pointer()
                            pointer.move(622, 332)
                            pointer.button(True)
                            pointer.button(False)
                        else:
                            one.do_action(0)
                        print(f"chose {name} ({role})")
                        break
        time.sleep(1)


sys.stdout.reconfigure(line_buffering=True)
what, rest = sys.argv[1], sys.argv[2:]
if what == "picture":
    picture(rest[0])
elif what == "names":
    for _, name, role, depth in everything():
        if name:
            print("  " * depth + f"{role}: {name}")
elif what == "push":
    sys.exit(0 if push(rest) else 1)
elif what == "answer":
    answer(float(rest[0]))
elif what == "keys":
    pointer = new_pointer()
    for is_down in (True, False):
        for code in rest if is_down else reversed(rest):
            pointer.do("NotifyKeyboardKeycode", "(ub)", int(code), is_down)
            time.sleep(0.05)
    time.sleep(0.3)
elif what in ("click", "drag"):
    pointer, at = new_pointer(), [int(n) for n in rest]
    pointer.move(at[0], at[1])
    pointer.button(True)
    if what == "drag":
        for n in range(12):
            pointer.do("NotifyPointerMotionRelative", "(dd)", (at[2] - at[0]) / 12, (at[3] - at[1]) / 12)
            time.sleep(0.03)
    pointer.button(False)
