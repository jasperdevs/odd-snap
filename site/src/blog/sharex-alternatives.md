---
title: ShareX alternatives if you want something simpler
description: ShareX does a lot, and that can be too much. How OddSnap, Snipping Tool, Greenshot, and Flameshot compare, and when to keep ShareX.
date: 2026-12-24
order: 2
group: Comparisons
picture: tools
---
If ShareX feels like too much, OddSnap gives you scrolling capture, text copying, recording, and uploads with fewer settings. If you need less than that, Greenshot, Flameshot, or the Snipping Tool in Windows may do.

OddSnap is our own app, so take our word for it with that in mind. ShareX is also free, open source, and very much alive, and we say below who should keep it.

## OddSnap: many of the same tools, fewer settings

1. [Install OddSnap](/downloads/). There's no account.
2. Press [[Alt+Shift+S]]. One toolbar opens with the tools in it.
3. Drag over what you want, draw on it if you like, and copy or save it.
4. In settings under **Tools**, turn off what you don't use and drag the rest into order.

![Turning tools off and putting the rest in order in OddSnap](tools)

What works differently from ShareX:

- **You can change your mind.** Open a saved screenshot again, and what you drew can still be moved, recolored, or removed. In ShareX, drawings can be edited until the final picture is made.
- **It covers words you choose.** Type a name or an address once, and OddSnap blacks it out in screenshots before they are saved. It can miss small or fancy text and doesn't cover recordings, so look before you send.
- **It makes captions.** What you say in a recording becomes subtitles, on your own computer.
- **It's released for Mac and Linux too.** ShareX has [test builds for those](/blog/sharex-for-mac-and-linux/).

ShareX has the edge in other places. It has many more tools, it can upload to services you set up yourself, and it records video without FFmpeg. OddSnap downloads FFmpeg once when you first want video. GIFs work without it.

## How they compare

| | ShareX | OddSnap | Snipping Tool | Greenshot | Flameshot |
|---|---|---|---|---|---|
| Price | Free | Free | Comes with Windows | Free | Free |
| Installer for Windows | 168 MB | 19 MB | Comes with Windows | 4 MB | 19 MB |
| Scrolling capture | Yes | Yes | No | Internet Explorer only | No |
| Copies text | Yes | Yes | Yes | Yes | No |
| Records | Video and GIF | Video and GIF | Video, GIF up to 30 seconds | Not mentioned | No |
| Change drawings after saving | Until the final picture is made | Yes | Not mentioned | Yes, in .greenshot files | Not mentioned |
| Uploads | Many, and your own | 21 places | Windows share menu | Several, such as Imgur | Imgur |

This is from the makers' own pages in December 2026. "Not mentioned" means we didn't find it there, not that it's missing for sure. OddSnap's installer also gets Microsoft's .NET if your PC doesn't have it.

## Other ways

**Greenshot** does the classic things well: an area, a window, or the whole screen from [[PrtSc]], then an editor with arrows, text, and blur. It can send pictures to Dropbox, Confluence, or Jira, which helps if your day is full of tickets.

**Flameshot** lets you draw right on the area you selected, before anything is saved. It's a good fit if arrows and boxes are all you need. If you miss scrolling or text, see [Flameshot alternatives](/blog/flameshot-alternatives/).

**Snipping Tool** is already on your PC. Press [[Win+Shift+S]], drag, and paste. It copies text and can cover email addresses and phone numbers.

## Who should stay with ShareX

Stay if you use any of these:

- your own custom uploaders
- steps that run by themselves after each capture
- the extra tools, such as the image splitter, the video converter, or the hash checker

The simpler apps here, OddSnap included, don't replace all of that.

And check your version first. A lot of what people write about ShareX describes the old one. Version 22 came out in October 2026 with a rewritten interface. You can now arrange its capture toolbar, it reads text in over 100 languages on your computer, and it can search the text inside your captures. If your version starts with a number below 22, update and give it a day before you decide.

## Try a new app without losing ShareX

You don't have to uninstall anything. Close ShareX from its tray icon while you try the other app. If both want the same shortcut, only one of them gets it, and the other seems to do nothing. If Windows itself takes the key, see [Print Screen opens Snipping Tool](/blog/print-screen-opens-snipping-tool/).

## Questions

### Is ShareX still being developed?

Yes, very actively. Version 22.5 came out on November 26, 2026.

### Is OddSnap really free?

Yes. There are no ads and no paid version, and the source code is public under the GPL-3.0 license. ShareX, Greenshot, and Flameshot are free and open source as well.

## Sources

- [ShareX](https://getsharex.com/), its [changelog](https://getsharex.com/changelog), and its [image editor](https://getsharex.com/docs/image-editor)
- [Use Snipping Tool to capture screenshots, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
- [Greenshot](https://getgreenshot.org/), its [guide to capturing](https://github.com/greenshot/greenshot/blob/main/docs/capture-user-guide.md), and its [upload plug-ins](https://github.com/greenshot/greenshot/releases/tag/v1.3.323)
- [Flameshot](https://github.com/flameshot-org/flameshot) and its requests for [scrolling](https://github.com/flameshot-org/flameshot/issues/1130), [text](https://github.com/flameshot-org/flameshot/issues/702), and [recording](https://github.com/flameshot-org/flameshot/issues/3688)
