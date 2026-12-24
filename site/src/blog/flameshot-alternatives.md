---
title: Flameshot alternatives with scrolling and text copying
description: Flameshot can't scroll or copy text yet. An app that does both on every system, where the requests stand, and a workaround for Linux.
date: 2026-12-24
order: 16
group: Comparisons
picture: editor
---
Flameshot has no scrolling capture and can't copy text from the screen, as of version 15 from November 2026. OddSnap does both, on the same three systems: Windows, Mac, and Linux.

OddSnap is our own app, so take our word for it with that in mind. It's free and open source, like Flameshot. ShareX, Shottr, and Spectacle are other options, and there's a way to add text copying to Flameshot itself on Linux.

## OddSnap: scroll, copy text, and still draw first

You select an area and can draw on it before you save, much like in Flameshot. [Install OddSnap](/downloads/), then try the two things you were missing.

**A long page or chat**

1. Press [[Alt+Shift+S]], or [[Option+Shift+S]] on a Mac.
2. Choose **Scroll capture** and drag over the part that scrolls.
3. Scroll down slowly, then press **Finish**.

![A long article being captured while it scrolls, next to the finished picture](scrolling)

**Text you can't select**

1. Press [[Alt+Shift+T]], or [[Option+Shift+T]] on a Mac.
2. Drag over the words and paste them where you need them.

On Linux this uses Tesseract, so install that first with your software manager. More in [how to copy text from a picture](/blog/copy-text-from-picture/).

You also get screen recording, and drawings you can still move or remove after saving. Recording on Wayland needs GStreamer.

## Will Flameshot get these features?

- **Scrolling:** maybe. The request is still open. In November 2026 one of its makers wrote that it's "on the table," and that they would welcome the code from someone. It would be a big change.
- **Copying text:** not in the app itself. One of the makers says it belongs in a plug-in, and the plug-in system isn't finished.
- **Recording:** no. They closed that request because it's outside what Flameshot is for.

That's a choice, not neglect. Flameshot stays focused on purpose and gets regular updates.

## Keep Flameshot and copy text anyway

On Linux with X11, you can hand the capture to Tesseract. Someone shared this command in the request on GitHub:

`flameshot gui --raw | tesseract stdin stdout | xclip -in -selection clipboard`

1. Install `tesseract-ocr` (or `tesseract`) and `xclip` with your software manager.
2. Run the command in a terminal, select an area, and confirm it.
3. Paste. If it works, give the command a shortcut in the keyboard settings of your desktop.

We haven't checked it on every desktop. `xclip` is made for X11, so Wayland needs another clipboard tool.

## How they compare

| App | Runs on | Price | Scrolling | Copies text | Records |
|---|---|---|---|---|---|
| Flameshot | Windows, Mac, Linux | Free | No | No | No |
| OddSnap | Windows, Mac, Linux | Free | Yes | Yes | Yes |
| ShareX | Windows | Free | Yes | Yes | Yes |
| Shottr | Mac | Free, $12 for work | Yes | Yes | Not mentioned |
| CleanShot X | Mac | $35 once | Yes | Yes | Yes |
| Spectacle | Linux | Free | No | Yes, since Plasma 6.6 | Yes |
| Snipping Tool | Windows | Comes with Windows | No | Yes | Yes |

Prices are from December 2026. "Not mentioned" means the app's site doesn't talk about it.

## Other ways

**ShareX** scrolls by itself and has many more tools than Flameshot or OddSnap, with more settings to match.

**Shottr** is a light Mac app for screenshots. **CleanShot X** adds recording with a strong video editor.

**Spectacle** is a good fit on KDE Plasma if you don't need scrolling. KDE closed that request, because it can't be done without help from each app.

## Who should stay with Flameshot

Stay if you select, draw an arrow, and paste, and that's your whole day. Flameshot is made for that, many Linux systems have it in their software manager, and you can control it from the command line and through D-Bus.

## Questions

### Why does Flameshot ask which monitor to capture?

That is new since version 14, from June 2026. Before, on Windows and Linux, it covered all monitors at once. Since version 15 you can choose with the keyboard.

### Does Flameshot work on Wayland?

Yes, but its page calls support on GNOME and Plasma experimental. If your captures are black or fail, see [what works on Wayland](/blog/screenshots-on-wayland/).

### Can Flameshot blur text?

Yes, it can blur and pixelate. For passwords, draw a solid box instead. [Blur isn't always enough](/blog/is-blur-enough-to-hide-text/).

## Sources

- Flameshot on GitHub: [about the app](https://github.com/flameshot-org/flameshot), [releases](https://github.com/flameshot-org/flameshot/releases), and the requests for [scrolling](https://github.com/flameshot-org/flameshot/issues/1130), [text](https://github.com/flameshot-org/flameshot/issues/702), and [recording](https://github.com/flameshot-org/flameshot/issues/3688)
- [Scrolling screenshot, ShareX](https://getsharex.com/docs/scrolling-screenshot)
- [Shottr](https://shottr.cc/) and [CleanShot's features](https://cleanshot.com/features)
- Spectacle: [text recognition](https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/) and [the request for scrolling](https://bugs.kde.org/show_bug.cgi?id=450719)
- [Snipping Tool, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
