---
title: How to make a video small enough for Discord
description: Get a screen recording under Discord's upload limit. Pick a size and OddSnap makes a copy that fits, or cut it first for a sharper one.
date: 2026-12-24
order: 12
group: Guides
picture: smaller
---
Record it with OddSnap, choose **Make smaller**, and type the size it has to fit into. In December 2026, that is 20 MB per file on Discord without Nitro.

Discord changes this number now and then, so check [its own page](https://support.discord.com/hc/en-us/articles/25444343291031-File-Attachments-FAQ) if a file is refused. The steps stay the same with any limit.

## Make a copy that fits

![Choosing a size in MB for a recording](smaller)

1. [Install OddSnap](/downloads/). It's free, for Windows, Mac, and Linux.
2. Record with [[Alt+Shift+R]] (Mac: [[Option+Shift+R]]). For video, OddSnap downloads FFmpeg once, when you ask it to.
3. Open the history, find the recording, and choose **Make smaller** in its menu.
4. Type `20`, or whatever your limit is, and press **Save as new**.

The original stays as it was. OddSnap lowers the quality first, and only makes the picture smaller if that isn't enough.

To skip this step next time, set **Max recording size** in the settings under **Recording**. Choose 10 MB there and every new recording fits by itself, on Discord and in a lot of other places.

## Cut it first, and it looks better

A size limit is a fixed amount of room, shared by every second of the video. Cut a two-minute clip to one minute, and each second gets twice as much.

![Cutting parts out of a recording](edit-recording)

In OddSnap, choose **Edit** on the recording. You can cut the ends, take out a part in the middle, and speed through the slow bits. Do that first, then make it smaller.

Three more things help:

- **Record less screen.** Select the one window you want to show, not the whole monitor.
- **Use MP4, not GIF.** A GIF of the same clip is usually a much bigger file, and it has no sound.
- **Keep the picture calm.** A still window needs little room. A fast game needs a lot, so make those clips shorter.

## The limits

| Where | Largest file |
|---|---|
| Discord, free | 20 MB (10 MB until August 2026) |
| Discord, Nitro Basic | 50 MB |
| Discord, Nitro | Up to 1 GB |
| GitHub, pictures and GIFs | 10 MB |
| GitHub, videos on a free plan | 10 MB |

Checked on December 24, 2026. Many websites still give 10 MB for Discord, which was right until August 2026. Discord also says that it's trying out other limits, so some people can send more. A boosted server can have a higher limit as well.

## When Discord still refuses it

- **It's right at the limit.** Go a little lower, such as 19 MB. Programs don't all count a megabyte the same way.
- **You're sending from a phone.** Discord now checks the size before it shrinks the file, so the original has to fit.
- **OddSnap says the recording is too long to fit.** Then each second would get too little room. Cut it, or allow a larger file.
- **It uploads but doesn't play.** Send an MP4. Discord lists MP4 and MOV among the files people can upload.

## Other ways

**For a video that isn't from OddSnap, on Windows:** Clipchamp can export it at 720p or 480p, which makes a smaller file. You choose a resolution there, not a size, so you may need a second try.

**On a Mac:** open the video in QuickTime Player. Cut it with **Edit**, **Trim**, then choose **File**, **Export As**, and 720p or 480p.

**Or send a link.** For something long, a link keeps the full quality. OddSnap can upload to 21 places, such as Google Drive or Dropbox, and copies the link. Anyone who has the link may be able to open it, so think about what is in the video.

## Questions

### Should I pay for Nitro just for this?

If you send long videos every week, it can be worth it. For a clip now and then, cutting it costs nothing.

### Does making it smaller hurt the quality?

A little, and more the longer the video is. Text gets soft first. If people have to read something in it, send [a screenshot](/blog/screenshot-windows-11/) next to the video.

### Can I send a GIF instead?

For a few seconds without sound, yes. Here is [how to record one](/blog/record-screen-as-gif/), and **Make smaller** works on those too. For anything longer, use [a video](/blog/record-screen-with-sound/).

## Sources

- [File Attachments FAQ, Discord](https://support.discord.com/hc/en-us/articles/25444343291031-File-Attachments-FAQ)
- [Account caps, server caps, and more, Discord](https://support.discord.com/hc/en-us/articles/33694251638295-Discord-Account-Caps-Server-Caps-and-More)
- [Discord raises free upload limit to 20MB, Dexerto](https://www.dexerto.com/entertainment/discord-raises-free-upload-limit-to-20mb-after-lowering-it-two-years-ago-3398251/)
- [Attaching files, GitHub](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files)
- [How to choose the right export resolution, Clipchamp](https://support.microsoft.com/en-us/clipchamp/how-to-choose-the-right-export-resolution)
- [Export movies](https://support.apple.com/guide/quicktime-player/export-movies-qtp20e395859/mac) and [trim a movie](https://support.apple.com/guide/quicktime-player/trim-a-movie-or-clip-qtpf2115f6fd/mac) in QuickTime Player, Apple
