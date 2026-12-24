---
title: How to record your screen as a GIF
description: Record a part of your screen as a GIF for a chat or a bug report, keep the file small, and know when a video is the better choice.
date: 2026-12-24
order: 5
group: Guides
picture: format
---
Press [[Alt+Shift+R]] in OddSnap, choose **GIF**, and drag over the part you want to show. When you stop, you have a GIF that you can paste into a chat, an email, or a bug report.

You don't need to record a video first and convert it.

## Record a GIF

![Choosing between GIF and video formats before recording](format)

1. [Install OddSnap](/downloads/). It's free, and GIFs work right away without any other download.
2. Press [[Alt+Shift+R]], or [[Option+Shift+R]] on a Mac.
3. Choose **GIF** in the bar at the top of the screen.
4. Drag over the area.
5. Do what you want to show, then press **Stop**.

If you make GIFs all the time, set a shortcut for **Record GIF** in settings under **Tools**. Then GIF is already chosen when you start.

## Keep it small

A GIF gets large quickly, because it stores picture after picture. These help:

- **Record a small area.** One button and the menu it opens, not the whole window. Half the width and half the height is a quarter of the pixels.
- **Keep it short.** Practice once, then record. Five seconds are enough for most things.
- **Move less.** Scrolling and videos in the background change every pixel.
- **Lower the resolution.** In settings, under **Recording**, you can limit it to 720p or 480p.

Know the limit of the place you send it to. GitHub, for example, takes GIFs up to 10 MB. If yours is too large, choose **Make smaller** in OddSnap and pick a size. That needs FFmpeg, a free helper that OddSnap can download for you.

## Make people see what you mean

A GIF starts by itself and repeats, so nobody knows where the beginning is. Wait a second before the first click, and a second at the end, so there is a clear pause.

You can also turn on **Show clicks** and **Show keys**. Every click gets a ring, and your shortcuts appear at the bottom. On Linux with Wayland this isn't available, because apps can't see clicks and keys there.

## GIF or video?

| Use a GIF for | Use a video for |
|---|---|
| Something under ten seconds or so | Anything longer |
| Places that don't play videos | Chat apps, which play them fine |
| One click, one bug, one animation | Anything where sound matters |

A GIF never has sound. If you want to talk, [record a video with sound](/blog/record-screen-with-sound/). And if a video is too large, you can [make it fit](/blog/make-video-smaller-for-discord/), which often looks better than a GIF of the same size. In OddSnap, you only choose MP4 instead of GIF in the same bar. Video needs FFmpeg too.

## Other ways

**Windows 11.** Record with Snipping Tool ([[Win+Shift+R]]), then choose **GIF**, pick low or high quality, and save it. It uses the first 30 seconds at most.

**Mac.** The built-in recorder saves .mov videos. Apple's page about it doesn't mention GIFs. CleanShot X can record them, and is a paid app.

**Linux with KDE.** Spectacle can record a GIF. Its own list calls the format "compatible, but inefficient" and offers animated WebP as the better one. That's good advice if the place you send it to can show WebP.

## Questions

### Why does my GIF look grainy?

The format can only use 256 colors in a picture. Buttons and text look fine, but photos and soft color changes turn into dots or stripes. Record those as a video.

### Can I record a GIF without showing my whole screen?

Yes, you always choose the area yourself. Still look at what's in it: a notification that pops up there is recorded too. Turn on Do Not Disturb first.

### Does it work offline?

Yes. OddSnap makes the GIF on your computer and uploads nothing unless you choose to.

## Sources

- [Use Snipping Tool to capture screenshots, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
- [Record the screen on Mac, Apple](https://support.apple.com/en-us/102618)
- [Formats in Spectacle, KDE](https://github.com/KDE/spectacle/blob/master/src/VideoFormatModel.cpp)
- [CleanShot X features](https://cleanshot.com/features)
- [Attaching files, GitHub](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files)
- [GIF89a specification, W3C](https://www.w3.org/Graphics/GIF/spec-gif89a.txt)
