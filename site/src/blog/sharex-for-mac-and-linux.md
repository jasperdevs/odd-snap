---
title: ShareX for Mac and Linux: what you can use today
description: ShareX has only test builds for Mac and Linux so far. What to use on both right now, and how to try the test builds.
date: 2026-12-24
group: Comparisons
picture: settings
---
ShareX is only released for Windows. For Mac and Linux there are public test builds, as of December 2026, and the makers say they "are for testing and are not releases."

If you want a finished app with many of the same tools, OddSnap runs on Mac, Linux, and Windows. It's our own app, so take our word for it with that in mind. It is free and open source, like ShareX.

## What you get with OddSnap

A lot of what people use ShareX for is here: capture an area, a window, or something that scrolls, copy text from the screen, record video or GIFs, pick a color, measure in pixels, read a QR code, and upload to 21 places.

![OddSnap's settings on a Mac](settings)

1. [Download OddSnap](/downloads/) for your system. You need macOS 13 or newer, or almost any Linux distribution.
2. On a Mac, drag it into Applications. On Linux, allow the AppImage to run as a program and open it.
3. Press [[Option+Shift+S]] on a Mac, or [[Alt+Shift+S]] on Linux, and pick a tool.
4. Give your favorite tools their own shortcuts in settings, under **Tools**.

Two things it does differently from ShareX:

- **Drawings stay editable.** Open a saved screenshot again and you can still move, recolor, or remove what you drew.
- **It hides the words you choose.** Type a name once, and it's blacked out in every screenshot before it's saved. It can miss small or fancy text and doesn't cover recordings, so look before you send.

Good to know before you start: ShareX on Windows has more tools and settings than OddSnap. OddSnap's Mac and Linux versions are much newer than its Windows version. On Linux, copying text needs Tesseract, and recording on Wayland needs GStreamer. Both are in your software manager.

## How to try the ShareX test builds

1. Sign in to GitHub. A free account is enough, but GitHub gives these files only to people who are signed in.
2. Open the [ShareX page for Mac and Linux builds](https://getsharex.com/artifacts/).
3. Pick the right file. M1 Macs and newer need arm64, Intel Macs need x64. On Linux, type `uname -m` in a terminal: x86_64 means x64, and aarch64 means ARM64.
4. Unzip it. Inside is a .dmg for Mac, or a .deb, .rpm, AppImage, or .tar.gz for Linux.

Each build is kept for 90 days. If an old link stops working, go back to the page for a newer one.

Testers share their results in [one long thread on GitHub](https://github.com/ShareX/ShareX/issues/8867). On Linux with Xfce, people report that screenshots, shortcuts, and recording work. On KDE with Wayland and several monitors, some saw the selection in the wrong place. A Mac tester reported wrong colors and a crash, and the makers say newer builds fix both. This changes from week to week, so read the newest messages first.

## How they compare

| App | Runs on | Price | Scrolling | Copies text | Records |
|---|---|---|---|---|---|
| ShareX | Windows, test builds for Mac and Linux | Free | Yes, on Windows | Yes, on Windows | Yes, on Windows |
| OddSnap | Windows, Mac, Linux | Free | Yes | Yes | Yes |
| CleanShot X | Mac | $35 once | Yes | Yes | Yes |
| Shottr | Mac | Free, $12 for work | Yes | Yes | Not mentioned |
| Spectacle | Linux | Free | No | Yes, since Plasma 6.6 | Yes |
| Flameshot | Windows, Mac, Linux | Free | No | No | No |

Prices are from December 2026. "Not mentioned" means the app's site doesn't talk about it. The test builds are still changing, so the table shows what ShareX does on Windows.

## Other ways

- **CleanShot X** is a paid Mac app. Its video editor goes further than OddSnap's, with zooms that follow the cursor. See [CleanShot alternatives](/blog/cleanshot-alternatives/).
- **Shottr** is a very small Mac app for screenshots.
- **Spectacle** comes from KDE, so if you use Plasma you may have it already.
- **Flameshot** is good for drawing on a capture right away.

## Who should wait for ShareX

Wait, or help test, if you depend on your own custom uploaders or on steps that run by themselves after each capture. ShareX is stronger there, and setting that up again somewhere else takes time.

On Windows, this is no reason to leave. ShareX was rewritten there in October 2026 and gets updates often.

## Questions

### When will ShareX for Mac and Linux be released?

We found no date. The work is planned for version 23, and the task was still open in December 2026.

### Can I install ShareX with Flatpak?

Not from the page with the test builds. The makers do list Flatpak as a goal.

### Why does Wayland cause trouble for screenshot apps?

On Wayland, an app has to ask your desktop for a picture of the screen, and each desktop answers a little differently. Here is [what works on Wayland](/blog/screenshots-on-wayland/).

## Sources

- [macOS and Linux builds, ShareX](https://getsharex.com/artifacts/)
- [ShareX on Windows, macOS, and Linux, GitHub](https://github.com/ShareX/ShareX/issues/8867)
- [Changelog, ShareX](https://getsharex.com/changelog)
- CleanShot: [pricing](https://cleanshot.com/pricing) and [features](https://cleanshot.com/features)
- [Shottr](https://shottr.cc/) and [its prices](https://shottr.cc/purchase.html)
- Spectacle: [text recognition](https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/) and [the request for scrolling](https://bugs.kde.org/show_bug.cgi?id=450719)
- Flameshot requests: [scrolling](https://github.com/flameshot-org/flameshot/issues/1130), [text](https://github.com/flameshot-org/flameshot/issues/702), and [recording](https://github.com/flameshot-org/flameshot/issues/3688)
