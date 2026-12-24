---
title: How to record your screen with sound
description: Record your screen with your voice, the sound of your computer, or both, on Windows, Mac, and Linux. And how to fix a silent recording.
date: 2026-12-24
order: 10
group: Guides
picture: recording
---
Press [[Alt+Shift+R]] in OddSnap, choose MP4, and drag over the part of the screen you want. It records the sound of your computer from the start, and your voice too once you turn on the microphone in settings.

Those are two separate things. If you mix them up, the sound you wanted is missing.

## Which sound do you need?

- **The sound of your computer:** what comes out of your speakers. A video, a game, the other people in a call.
- **The microphone:** your voice, and everything else in the room.
- **Both:** when you explain something that makes a sound itself.

## Record with OddSnap

![Recording a part of the screen with sound](recording)

1. [Install OddSnap](/downloads/) for Windows, Mac, or Linux. It's free.
2. Open settings and go to **Recording**. **Record desktop audio** is on already. Turn on **Record microphone** if you want to talk.
3. If video isn't available yet, choose **Install** next to FFmpeg there. OddSnap needs it for video, and only has to get it once.
4. Press [[Alt+Shift+R]], or [[Option+Shift+R]] on a Mac.
5. Choose **MP4** in the bar at the top. A GIF has no sound.
6. Drag over the area and start talking. You can pause whenever you like.
7. Press **Stop**.

Afterward you can cut the ends, take out a part in the middle, and speed through the slow bits. OddSnap can also write what you say into the video.

![Captions made from what is said in the recording](captions)

Captions help everyone who watches without sound. They're made on your computer.

## Record five seconds first

Before you record for twenty minutes, make a short test, play it, and listen for both sounds. If one is missing:

- **No voice.** Check that the right microphone is chosen in settings. A laptop with a headset has two. Then check that the system lets the app use the microphone, in the privacy settings.
- **No computer sound.** Check which output is chosen. If you plugged in headphones, the sound may now go somewhere else.
- **An echo.** Your microphone hears your speakers. Wear headphones.
- **No sound in the file at all.** Look at the format. If it's a GIF, that's why.

## Other ways

**Windows 11.** [[Win+Shift+R]] starts a recording with Snipping Tool, and you turn on the microphone before you press **Start**. For the sound of the computer, look at **Screen recording** in the settings of Snipping Tool. Microsoft's help page describes only the microphone, so make a short test.

**Mac.** Press [[Shift+Cmd+5]] and click **Options**. You can pick a microphone there. The sound of the Mac itself, **Include System Audio**, needs macOS 27. OddSnap records it from macOS 13 on.

**Linux with KDE.** Spectacle records your microphone, the computer, or both since Plasma 6.8. Press [[Meta+Shift+R]] for an area or [[Meta+Alt+R]] for the screen.

**Linux with GNOME.** Press [[Print]], then [[V]] to switch to recording. GNOME's help page doesn't say anything about sound, so don't count on it.

If you make videos often and want zooms and a smooth pointer, look at CleanShot X on a Mac. Its video editor does more than OddSnap's.

## Questions

### Can I record a video call?

Yes, with computer sound for the others and the microphone for you. Ask them first. In many places you need their permission to record a call.

### Why is a movie black in my recording?

Some apps don't allow their windows to be recorded. Apple gives its own TV app as an example. That comes from the app, not from the recorder.

### How do I send it if it's too large?

Cut what you don't need, then make it smaller. Here is [how to fit a video into Discord's limit](/blog/make-video-smaller-for-discord/). For a few seconds without sound, a [GIF](/blog/record-screen-as-gif/) can be easier.

## Sources

- [Record the screen on Mac, Apple](https://support.apple.com/en-us/102618)
- [Use Snipping Tool to capture screenshots, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
- [How do I screen record with audio, Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/5568788/how-do-i-screen-record-on-windows-11-with-audio)
- [Audio recording in Spectacle, KDE](https://blogs.kde.org/2026/07/11/this-week-in-plasma-audio-recording-in-spectacle/)
- [Shortcuts of Spectacle, KDE](https://github.com/KDE/spectacle/blob/master/desktop/org.kde.spectacle.desktop.cmake)
- [Take a screenshot or record the screen, GNOME](https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html)
- [CleanShot X features](https://cleanshot.com/features)
