---
title: How to find a color or measure pixels on screen
description: Copy the exact color of any pixel and measure the size of anything on your screen, on Windows, Mac, and Linux.
date: 2026-12-24
order: 17
group: Guides
picture: color-picker
---
Press [[Alt+Shift+C]] in OddSnap and click any spot on your screen, and its color code is copied. To measure something, choose the ruler and drag from one side to the other.

Both work on anything you can see: a website, a photo, a paused video, or an app that you can't look into.

## Copy a color

![Zooming in on a pixel to copy its color](color-picker)

1. [Install OddSnap](/downloads/). It's free for Windows, Mac, and Linux.
2. Press [[Alt+Shift+C]], or [[Option+Shift+C]] on a Mac.
3. Move the pointer over the color. The magnifier shows the single pixels.
4. Click. The color code is copied, six characters like `3B82F6`.

OddSnap copies it without the # in front. Type it yourself if you need one. Every color you pick stays in the history, so you can collect a whole set first and copy them again later.

## Measure something

![Measuring a distance in pixels with the ruler](ruler)

1. Press [[Alt+Shift+S]] and choose **Ruler** in the toolbar. If you don't see it, look in the menu with more tools.
2. Drag from one edge to the other.
3. Read the label next to the line. It shows the length, the width and height, and the angle.

Hold [[Shift]] while you drag to keep the line perfectly straight. If you drag from corner to corner, you get the width and height of a box in one go.

The line is part of the picture if you now take a screenshot. That's useful to show somebody that a button is 4 pixels too far to the left. If you measure often, give the ruler its own shortcut in settings under **Tools**.

## Why the color isn't what you expected

- **You hit the edge of a letter.** Letters have soft edges in mixed colors. Zoom in on the page and pick from the middle of a thick stroke.
- **The pointer changed it.** Many buttons get another color when you point at them. [Take a screenshot](/blog/screenshot-windows-11/) with the pointer somewhere else, then pick from that.
- **It's a photo or a gradient.** Two pixels next to each other are rarely the same. Pick a few and choose the one in the middle.
- **It's a compressed picture.** JPEG files and videos change colors a little. If you need the exact color of a logo, ask for the original file.
- **It's see-through.** You always get the mix that you see, not the color that somebody typed in.

## Why the size isn't what you expected

Screens with a scale of 125%, 150%, or more draw everything with extra pixels. A button that's 100 pixels wide in the design covers 150 pixels of the screen at 150%. The zoom of your browser does the same again.

To compare with a design, set the browser zoom to 100% and divide by the scale of your screen. For example, 150 measured pixels at 150% are 100 in the design.

## Other ways

**Windows.** PowerToys is free, from Microsoft, and has both. [[Win+Shift+C]] opens its color picker, which offers more formats than OddSnap, and even your own. [[Win+Ctrl+Shift+M]] opens the ruler. It finds edges by itself, so for the space between two things you only have to point there. If you do this all day on Windows, it's a very good choice. Snipping Tool has a color picker as well, but only on Copilot+ PCs.

**Mac.** Digital Color Meter comes with macOS. It shows the color under the pointer, and [[Shift+Cmd+C]] copies it as text. You can change the color space there, which matters if you work with exact colors.

**A website you can inspect.** Right-click the element and choose **Inspect**. You see the real color and size from the code, without any guessing.

## Questions

### How do I turn the code into RGB?

The six characters are three pairs: red, green, and blue. Each goes from 00 to FF, which is 0 to 255. So `FF0000` is 255, 0, 0, a pure red. Most design apps accept both.

### Can I get a color from a photo of a real thing?

You get the color in the photo. The light and the camera changed it, so don't buy paint with it.

### Can I measure in inches or centimeters?

OddSnap measures in pixels. PowerToys can also show inches, centimeters, and millimeters.

If you want to point out what you measured, see how to [take a screenshot of a menu before it closes](/blog/screenshot-a-menu-or-tooltip/).

## Sources

- [Color Picker, PowerToys](https://learn.microsoft.com/en-us/windows/powertoys/color-picker)
- [Screen Ruler, PowerToys](https://learn.microsoft.com/en-us/windows/powertoys/screen-ruler)
- [Use Snipping Tool to capture screenshots, Microsoft](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b)
- [Digital Color Meter User Guide, Apple](https://support.apple.com/en-gb/guide/digital-color-meter/welcome/mac)
