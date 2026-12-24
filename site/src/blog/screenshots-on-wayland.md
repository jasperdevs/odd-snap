---
title: Screenshots on Wayland, and why some apps fail
description: Black pictures, errors, and dead shortcuts on Wayland have the same cause. Here is what to check, and how screenshot apps work there.
date: 2026-12-24
group: Guides
picture: select
---
On Wayland, an app can't look at the screen by itself. It has to ask your desktop, and if an app doesn't ask, or the desktop has nobody to answer, you get an error or a black picture instead of a screenshot.

So most problems are solved in one of three places: the part of the desktop that answers, the permission you gave, or the shortcut.

## Is it Wayland at all?

Open a terminal and type:

`echo $XDG_SESSION_TYPE`

It answers `wayland` or `x11`. With `x11`, apps can read the screen directly, and the cause is usually something else.

## Why it works like this

With the older X11, every program can see every other window and every key you press. That's handy for a screenshot tool, and just as handy for a program that spies on you.

Wayland stops that. Your desktop takes the picture and hands it to the app. The part that does this for all apps is called the **desktop portal**, in packages named `xdg-desktop-portal`. Global shortcuts are locked down in the same way.

## If the picture is black, or you get an error

1. **Update the app.** Old versions may still try to read the screen themselves. Flameshot, for example, mainly uses the portal since version 14.
2. **Check that the portal is installed.** You need two packages: `xdg-desktop-portal`, and the one for your desktop. That's `xdg-desktop-portal-gnome`, `xdg-desktop-portal-kde`, or `xdg-desktop-portal-hyprland`.
3. **Log out and in again,** so that the portal starts fresh.
4. **Check the permission.** If you clicked "no" the first time, the desktop can remember it and never ask again. Look for the app in your system settings and allow screenshots there. If there is no switch for Flameshot, its help page has commands that bring the question back.
5. **Try the tool of your desktop.** If [[Print]] works on GNOME or KDE, the desktop is fine and the app is the problem. More about those keys is in [how to take a screenshot on Linux](/blog/screenshot-linux/).

## If the shortcut does nothing

An app can't listen for keys on Wayland either. Newer desktops let apps ask for shortcuts through the portal, and then you decide which keys they get.

If that doesn't work, make the shortcut yourself. Open the keyboard settings of your desktop, add a custom shortcut, and give it the command of the app. For Flameshot that's `flameshot gui`. Ksnip says plainly that its own shortcuts don't work on Wayland, so there you need this too.

## How OddSnap does it

![Selecting an area of the screen](select)

[OddSnap](/downloads/) is free and works on Wayland and X11. On Wayland it does this:

- **Pictures** come from the portal. If your desktop asks for permission, allow it.
- **Shortcuts on KDE** are registered with KDE itself. You also find them in KDE's shortcut settings.
- **Shortcuts on GNOME** go through the portal from version 48. On older versions, like the one in Ubuntu 24.04, OddSnap adds them to the custom shortcuts in your keyboard settings.
- **Shortcuts elsewhere** depend on the portal of your desktop. If they don't work, add one yourself with the path of the AppImage and the word `capture` behind it. There are more words, like `text`, `color`, and `record`.
- **Recording** asks once which monitors it may see and remembers your answer. It needs GStreamer. On Ubuntu and Debian, the packages are `gstreamer1.0-tools` and `gstreamer1.0-pipewire`.

Some things don't work there:

- Pointing at a window to select it works only for apps that still run through X11. For the others, drag over the area.
- Clicks and keys can't be shown in a recording.
- OddSnap needs Xwayland for its own windows. If your system runs without it, it doesn't start.

## Other ways

If you want the fewest surprises, use what comes with your desktop. It belongs to the desktop and doesn't need to ask. **GNOME** has a simple tool for pictures and recordings. **Spectacle** on KDE does a lot more: it draws, records, and reads text since Plasma 6.6. It has no scrolling capture, and KDE closed the request for one.

Among other apps, **Flameshot** is good at quick drawings. On Wayland it asks which monitor you want to capture first. If you miss something in it, here are [alternatives to Flameshot](/blog/flameshot-alternatives/).

## Questions

### Why does it ask me every time?

That is up to the desktop. Flameshot's help page says GNOME has done this since version 41 to screenshot apps that aren't its own, and that an app can't turn it off.

### Should I go back to X11?

Only if you depend on something that doesn't work on Wayland. You lose the protection, so try the steps above first.

## Sources

- [Screenshot portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html) and [global shortcuts portal, XDG Desktop Portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
- [Wayland help, Flameshot](https://flameshot.org/docs/guide/wayland-help/) and [its releases](https://github.com/flameshot-org/flameshot/releases)
- [Ksnip and its known issues](https://github.com/ksnip/ksnip)
- [Take a screenshot or record the screen, GNOME](https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html)
- [Text recognition in Spectacle](https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/) and [the request for scrolling, KDE](https://bugs.kde.org/show_bug.cgi?id=450719)
- [Source code of OddSnap for Linux](https://github.com/jasperdevs/odd-snap)
