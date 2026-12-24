---
title: Where are my screenshots saved?
description: The exact screenshot folder on Windows, Mac, and Linux, and how to find one that isn't there.
date: 2026-12-24
group: Guides
picture: saved
---
On Windows, look in Pictures, then Screenshots. On a Mac, look on the desktop, and on Linux with GNOME, in Pictures, then Screenshots.

If it isn't there, it was probably only copied, or your Pictures folder has moved to OneDrive. Both are easy to check.

## The folders

| System | Pictures | Recordings |
|---|---|---|
| Windows 11 | Pictures\Screenshots | Videos\Screen Recordings |
| Mac | Desktop | Desktop |
| GNOME | Pictures/Screenshots | Videos/Screencasts |
| KDE Plasma | Pictures/Screenshots, if you saved it | Videos/Screencasts |
| OddSnap | Pictures/OddSnap | Pictures/OddSnap |

Folder names can be translated if your system isn't in English.

## It isn't there: Windows

1. **Was it only copied?** [[Alt+PrtSc]] never makes a file. Neither does [[PrtSc]] by itself when it copies the whole screen. Open Paint or a chat and press [[Ctrl+V]]. If the picture appears, save it now.
2. **Is it in OneDrive?** When OneDrive backs up your Pictures folder, the Screenshots folder moves along with it. Open OneDrive in File Explorer, then Pictures, then Screenshots.
3. **Did someone change the folder?** Open Snipping Tool, then **See more**, then **Settings**. You can see there where it saves and whether saving is on.

On Windows 10, [[Win+Shift+S]] only copies. You have to press **Save Snip** yourself.

## It isn't there: Mac

- With [[Control]] in the shortcut, the picture is copied and no file is made. Paste it with [[Cmd+V]].
- Press [[Shift+Cmd+5]] and click **Options**. The check mark under **Save to** shows the folder in use.
- Search for "Screenshot" in Finder. The files start with that word, followed by the date and time.

## It isn't there: Linux

On GNOME, every screenshot is saved. On KDE Plasma, [[Print]] opens the picture in Spectacle but doesn't save it. Close that window without saving, and the picture is gone. To save each one by itself, turn on **Save file to default folder** under **Configure...**.

## Find it by what was in it

The real trouble often isn't the folder. It's three hundred files called "Screenshot" and a date. OddSnap keeps a history of everything you capture, and you can search it by the words in the picture. Type part of an order number, a name, or an error message, and it comes up, even with a typo.

![Searching for a screenshot by the words in it](search)

1. [Install OddSnap](/downloads/). It's free, for Windows, Mac, and Linux.
2. Take your screenshots with [[Alt+Shift+S]] (Mac: [[Option+Shift+S]]).
3. Open the history and type what you remember.
4. Choose **Show in folder** to get to the file.

The files are in Pictures/OddSnap, sorted into a folder for each month. The search runs on your computer, and nothing is uploaded unless you choose to. It covers what you capture with OddSnap, not the older files in your other folders.

![The history with pictures, recordings, and copied text](saved)

ShareX, a free app for Windows, can search the text in captures too, if you turn that on.

## Questions

### Can I get back a screenshot I only copied?

Only if it's still on the clipboard. On Windows, press [[Win+V]] to see what you copied before. That works if clipboard history was already on, and the list is emptied when you restart the PC.

### How long does OddSnap keep my screenshots?

As long as you want. You choose that in its settings. Be careful when you tidy up, because deleting something from the history also deletes the file that was kept for it.

### Can I pick the folder myself?

Yes, on nearly every system. Here is [how to change the screenshot folder](/blog/change-screenshot-folder/).

## Sources

- [Use Snipping Tool to capture screenshots, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
- [Keyboard shortcuts in Windows, Microsoft](https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec)
- [Save screenshots to OneDrive, Microsoft](https://support.microsoft.com/en-us/onedrive/save-screenshots-to-onedrive-automatically)
- [Using the clipboard, Microsoft](https://support.microsoft.com/en-us/windows/using-the-clipboard-30375039-ce71-9fe4-5b30-21b7aab6b13f)
- [Take a screenshot on your Mac, Apple](https://support.apple.com/en-us/102646)
- [Screenshots and screencasts, GNOME](https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html)
- [Spectacle's default settings, KDE](https://github.com/KDE/spectacle/blob/master/src/Gui/SettingsDialog/spectacle.kcfg)
- [Changelog, ShareX](https://getsharex.com/changelog)
