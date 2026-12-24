---
title: Greenshot alternatives for Mac and Linux
description: Greenshot is active on Windows, but its Mac version is from 2020 and its site offers none for Linux. What to use instead.
date: 2026-12-24
group: Comparisons
picture: change-later
---
Greenshot is a Windows app first. Its Mac version costs $1.99 and was last updated in June 2020, and its download page has nothing for Linux.

OddSnap runs on both, and like Greenshot it's free, open source, and lets you change your drawings later. It's our own app, so take our word for it with that in mind. Shottr on a Mac and Ksnip or Flameshot on Linux are other good places to look.

## OddSnap on Mac and Linux

1. [Download OddSnap](/downloads/) for your system.
2. Press [[Option+Shift+S]] on a Mac, or [[Alt+Shift+S]] on Linux.
3. Drag over an area, add arrows, text, or blur, and copy or save it.

If you liked that a .greenshot file could be opened and changed again, this will feel familiar. Open a saved screenshot in OddSnap, and what you drew can still be moved, recolored, or removed.

![Moving an arrow in a screenshot that was already saved in OddSnap](change-later)

It also does things the stable Greenshot doesn't list, such as recording your screen, and it can scroll in any app. In Greenshot, scrolling is only for Internet Explorer.

It doesn't have Greenshot's direct links to Jira and Confluence, so there you'd paste the picture yourself. On Linux, copying text needs Tesseract, and recording on Wayland needs GStreamer, both from your software manager.

## Your old shortcuts

Greenshot uses [[PrtSc]] for an area, [[Alt+PrtSc]] for a window, [[Ctrl+PrtSc]] for the whole screen, and [[Shift+PrtSc]] for the last area again. In OddSnap you can give each of these a shortcut in settings, under **Tools**.

Your system has its own keys too:

- **Mac:** [[Shift+Cmd+4]] for an area, the same and then [[Space]] for a window, [[Shift+Cmd+3]] for the whole screen.
- **GNOME:** [[Print]] for the tool, [[Alt+Print]] for a window, [[Shift+Print]] for the whole screen.
- **KDE Plasma:** [[Meta+Shift+Print]] for an area, [[Meta+Print]] for a window, [[Shift+Print]] for the whole desktop.

## How they compare

| App | Runs on | Price | Blur or cover | Change drawings after saving | Copies text |
|---|---|---|---|---|---|
| Greenshot | Windows, older Mac version | Free, $1.99 on Mac | Yes | Yes, on Windows | Yes, on Windows |
| OddSnap | Windows, Mac, Linux | Free | Yes | Yes | Yes |
| Shottr | Mac | Free, $12 for work | Yes | Not mentioned | Yes |
| Ksnip | Windows, Mac, Linux | Free | Yes | Not mentioned | With a plug-in, not on Mac |
| Flameshot | Windows, Mac, Linux | Free | Yes | Not mentioned | No |
| Spectacle | Linux | Free | Yes | Not mentioned | Yes, since Plasma 6.6 |
| macOS Screenshot | Mac | Comes with the Mac | Not mentioned | Not mentioned | In Preview |

Prices are from December 2026. "Not mentioned" means we didn't find it on the app's pages, not that it's missing for sure.

## Other ways

**Shottr** (Mac) is small and made for marking up screenshots, with scrolling and a ruler. It's free to use, asks for money after 30 days, and needs a license for work.

**Ksnip** (Linux) opens your capture in a window with the tools around it, much like Greenshot. Its last stable version is from March 2023, and its maker is looking for help. On Wayland it can't use global shortcuts. More in [screenshots on Wayland](/blog/screenshots-on-wayland/).

**Flameshot** (both) puts the drawing tools right on the area you select. Version 15 came out in November 2026. See [Flameshot alternatives](/blog/flameshot-alternatives/) for what it leaves out.

**Spectacle** (Linux) comes from KDE. It draws, blurs, records, and copies text, and on Plasma you may have it already.

## Who should stay with Greenshot

Stay if you're happy with it on Windows. It's free, it's looked after, and its links to Jira, Confluence, and Dropbox are hard to beat for office work. Test versions of 1.4 can also find text you type and cover it.

The Mac version is a small risk at $1.99. It captures, highlights, and hides parts of a picture, and the money helps the project. But its own description warns that it's "NOT as feature-rich as you might expect."

## Questions

### Can I open .greenshot files on a Mac or on Linux?

Don't count on it. Before you move, open the ones you need in Greenshot on Windows and save them as PNG.

### Is Greenshot still maintained?

On Windows, yes. The latest stable version is from October 19, 2026. The Mac version hasn't had an update since June 29, 2020.

## Sources

- Greenshot: [downloads](https://getgreenshot.org/downloads/), [guide to capturing](https://github.com/greenshot/greenshot/blob/main/docs/capture-user-guide.md), [changes in 1.3](https://github.com/greenshot/greenshot/blob/main/docs/changelogs/CHANGELOG-1.3.md), and [hiding text in test versions](https://github.com/greenshot/greenshot/blob/main/docs/vNext/hiding-text.md)
- [Greenshot in the Mac App Store](https://apps.apple.com/us/app/greenshot/id1103915944)
- [Take a screenshot on Mac, Apple](https://support.apple.com/en-us/102646)
- [Screenshots, GNOME](https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html) and [Spectacle's shortcuts, KDE](https://github.com/KDE/spectacle/blob/master/desktop/org.kde.spectacle.desktop.cmake)
- [Shottr](https://shottr.cc/), [Ksnip](https://github.com/ksnip/ksnip), and [Flameshot's releases](https://github.com/flameshot-org/flameshot/releases)
