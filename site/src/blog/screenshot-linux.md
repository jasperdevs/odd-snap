---
title: How to take a screenshot on Linux (GNOME and KDE)
description: The screenshot keys on GNOME and KDE Plasma, where each one saves, and one app that works the same way on both.
date: 2026-12-24
order: 15
group: Guides
picture: full-screen
---
Press [[Print]]. On GNOME and on KDE Plasma it opens the screenshot tool, where you pick an area, a window, or the whole screen.

What happens after that is different. GNOME saves the picture by itself, while KDE Plasma waits for you to press save. If you don't know which one you have, look in the system settings under **About**.

## GNOME

Ubuntu and Fedora Workstation use GNOME unless you picked something else.

| What you want | Press |
|---|---|
| Choose first | [[Print]] |
| The window you're in | [[Alt+Print]] |
| The whole screen | [[Shift+Print]] |

After [[Print]], you can stay on the keyboard: [[S]] for an area, [[C]] for the screen, [[W]] for a window, [[P]] to show the mouse pointer, and [[Enter]] to take it.

Every picture is copied and also saved in Pictures, Screenshots.

## KDE Plasma

KDE's tool is called Spectacle.

| What you want | Press |
|---|---|
| Open Spectacle | [[Print]] or [[Meta+Shift+S]] |
| An area | [[Meta+Shift+Print]] |
| The window you're in | [[Meta+Print]] |
| The window under the pointer | [[Meta+Ctrl+Print]] |
| The whole desktop | [[Shift+Print]] |

[[Meta]] is the key with the Windows logo on most keyboards.

The keys for an area, a window, or the desktop save the picture directly. After [[Print]], Spectacle shows it in a window instead, and nothing is saved until you press **Save As**. To change that, click **Configure...** and turn on **Save file to default folder**. That page also has **Copy image to clipboard**, which is handy if you mostly paste into chats.

## The same on every desktop: OddSnap

If you switch between desktops, or use Windows or a Mac at work, it helps when the keys stay the same. OddSnap runs on most distributions, with GNOME, KDE Plasma, and others, on Wayland and X11. It's free, open source under GPL-3.0, and has no account.

![Capturing the whole screen with one shortcut](full-screen)

1. [Download the AppImage](/downloads/).
2. Right-click the file, open its properties, and allow it to run as a program. Then open it.
3. Press [[Alt+Shift+S]] and drag over what you want. On Wayland, your desktop may ask you to allow the shortcuts first.

It copies the picture, saves it in Pictures/OddSnap, and shows a preview. The toolbar also has scrolling capture, copying text, a color picker, and screen recording. You can still change your drawings after you saved the picture.

![Copying text from the screen](ocr)

Copying text needs Tesseract. It's in your software manager as `tesseract` or `tesseract-ocr`.

Want it on the [[Print]] key? Give OddSnap that key in its settings under **Tools**, and take it away from your desktop's own tool in the keyboard settings first.

## When it goes wrong

- **The picture is black, or an app says it can't capture.** Older apps read the screen directly, and Wayland doesn't allow that. Here is [what works on Wayland](/blog/screenshots-on-wayland/).
- **[[Print]] does nothing on a laptop.** Try it together with [[Fn]].
- **You took it but there's no file.** On KDE, that is normal after [[Print]], until you turn saving on. See [where screenshots are saved](/blog/where-are-my-screenshots-saved/).

## Questions

### How do I take a screenshot after a few seconds?

In Spectacle, set **Delay** before you take a new one. In OddSnap, choose 3, 5, or 10 seconds in the settings under **Capture**. It's useful for [menus that close](/blog/screenshot-a-menu-or-tooltip/).

### Can I record the screen too?

Yes. On GNOME, press [[Print]] and then [[V]] to switch to video. On KDE Plasma, [[Meta+Shift+R]] records an area. In OddSnap, it's [[Alt+Shift+R]].

### Can I use Flameshot instead?

Yes. Flameshot is free, gets regular updates, and lets you draw on a picture. It has no scrolling or text copying yet. We [compared the alternatives](/blog/flameshot-alternatives/).

## Sources

- [Screenshots and screencasts, GNOME](https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html)
- [Spectacle's default shortcuts, KDE](https://github.com/KDE/spectacle/blob/master/desktop/org.kde.spectacle.desktop.cmake)
- [The Spectacle Handbook, KDE](https://github.com/KDE/spectacle/blob/master/doc/index.docbook)
- [Spectacle's default settings, KDE](https://github.com/KDE/spectacle/blob/master/src/Gui/SettingsDialog/spectacle.kcfg)
- [Scrolling request](https://github.com/flameshot-org/flameshot/issues/1130) and [text request](https://github.com/flameshot-org/flameshot/issues/702), Flameshot
