---
title: How to screenshot a menu or tooltip before it closes
description: Menus and tooltips vanish when you press a shortcut. Use a short delay to catch them, and see what to do when that isn't enough.
date: 2026-12-24
group: Guides
picture: delay
---
Use a delay. Start the screenshot first, open the menu while it counts down, and the picture is taken with the menu still open.

The shortcut is what gets in the way. Many menus close as soon as you press a key or click somewhere else, and a tooltip goes away when the mouse moves. With a delay, your hands are already off the keyboard when it counts.

## With OddSnap

OddSnap can wait 3, 5, or 10 seconds. It works the same on Windows, Mac, and Linux.

![Setting a delay, then opening a menu while it counts down](delay)

1. [Install OddSnap](/downloads/). It's free and has no account.
2. In its settings, open **Capture** and set **Capture delay** to **3 seconds**.
3. Press [[Alt+Shift+S]] (Mac: [[Option+Shift+S]]). A small message counts down.
4. Open the menu, or rest the mouse on the button until the tooltip shows, and don't move.
5. At zero, the screen freezes with the menu in it. Now take your time and drag over the part you want.

Step 5 is what makes it easy. The menu is part of a still picture by then, so it can't close while you select.

The delay stays on until you set it back to **None**. If you document software often, that may be what you want.

## How long should it be?

- **3 seconds** for a right-click menu or a tooltip.
- **5 seconds** for a menu inside a menu.
- **10 seconds** when you have to click through a few steps, or switch to another window first.

Practice the way to the menu once before you start, so you don't have to look for it while the time runs.

## Tricky cases

- **The tooltip vanishes after a moment.** Some only stay for a few seconds. Wait with the mouse next to the button and move onto it when the count reaches 1.
- **You want to see the mouse pointer too.** Turn on **Show cursor in captures and recordings** in OddSnap's settings. It makes clear which button the tooltip belongs to.
- **The menu opens over something private.** Cover it before you share. A filled box is safer than blur, and here is [why](/blog/is-blur-enough-to-hide-text/).
- **It needs several clicks to explain.** Record it instead. [A short GIF](/blog/record-screen-as-gif/) shows the way to the menu, not only the menu.

## Point at the right line

A picture of a long menu leaves people searching. Put an arrow or a number next to the line you mean. You can draw it while the screen is frozen, before you select the area. Or open the picture later in the editor, and move the arrow again if it's in the wrong spot.

![Arrows and numbered steps on a screenshot](steps)

## Other ways

**On a Mac**, you often need no delay. Open the menu, press [[Shift+Cmd+4]], then [[Space]], and click the menu. You get just the menu, without the rest of the screen. For a tooltip, use the timer under **Options** in [[Shift+Cmd+5]].

**On Windows 11**, open Snipping Tool, click **Delay**, choose 1 to 5 seconds, and select **New**. The delay is in the app's window, so open that instead of pressing [[Win+Shift+S]].

**On KDE Plasma**, set **Delay** in Spectacle. In its mode for the window under the pointer, it can also capture only the open menu.

## Questions

### Why does the menu close when I press the shortcut?

Many menus are made to close when you press a key or go to another window, and a screenshot shortcut can do both. It depends on the app, so one menu may stay open while another is gone at once. A delay works for either kind.

### Can I take the same menu again without starting over?

The area, yes. Give **Last captured region** a shortcut under **Tools** in OddSnap, and it takes the exact same spot again. The delay works for that too.

### Does it work for a list that is longer than the screen?

A delay only catches what you can see. For a long list that stays open, use [a scrolling screenshot](/blog/scrolling-screenshot-windows-11/).

## Sources

- [Use Snipping Tool to capture screenshots, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
- [Take a screenshot on your Mac, Apple](https://support.apple.com/en-us/102646)
- [Take screenshots or screen recordings on Mac, Apple](https://support.apple.com/guide/mac-help/take-a-screenshot-mh26782/mac)
- [The Spectacle Handbook, KDE](https://github.com/KDE/spectacle/blob/master/doc/index.docbook)
