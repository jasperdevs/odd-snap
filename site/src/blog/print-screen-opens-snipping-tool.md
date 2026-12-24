---
title: Print Screen opens Snipping Tool: how to change it
description: Turn off one switch in Windows 11 and Print Screen is yours again. Here is where it is, and how to give the key to another app.
date: 2026-12-24
group: Guides
picture: win-shift-s
---
Open **Settings**, then **Accessibility**, then **Keyboard**, and turn off **Use the Print screen key to open screen capture**. From then on, [[PrtSc]] copies the whole screen again, or starts the screenshot app you give it to.

## Turn it off, step by step

1. Press [[Win+I]] to open **Settings**.
2. Choose **Accessibility** on the left, then **Keyboard**.
3. Find the switch for the Print Screen key and turn it off.
4. Close your screenshot app completely and open it again. Many apps ask for the key only when they start.

**The switch isn't there?** On some newer versions of Windows 11 it has moved to **Bluetooth & devices**, then **Keyboard**. The quickest way to either one: open Start, type `open screen`, and click the result about the Print Screen key.

The wording also differs a little between versions. One of Microsoft's pages calls it "Use the Print Screen button to open screen snipping". It's the same switch.

**On Windows 10**, it's under **Settings**, **Ease of Access**, **Keyboard**, and it's called **Print Screen shortcut**.

## Give the key to OddSnap

With the switch off, the key is free. In OddSnap, it can open the area selection with a toolbar for scrolling capture, copying text, drawing, and recording. OddSnap is free, open source, and has no account.

1. [Install OddSnap](/downloads/) and open its settings.
2. Go to **Tools** and find **Rectangle select**.
3. Click its shortcut and press [[PrtSc]].

[[PrtSc]] works by itself there, without [[Ctrl]] or [[Alt]]. You can give other tools a combination with it, such as [[Ctrl+PrtSc]] for the whole screen.

![Giving tools their own shortcuts](tools)

## Take over Win+Shift+S too

The switch only changes the Print Screen key. [[Win+Shift+S]] still opens Snipping Tool.

OddSnap can take it over. Set it the same way: click the shortcut in **Tools** and press [[Win+Shift+S]]. While OddSnap is running, it gets the keys before Windows does. When you close OddSnap, or choose another shortcut, Snipping Tool has them back.

![Win+Shift+S opening OddSnap instead](win-shift-s)

## It still doesn't work

- **Another app has the key.** Only one app can have it. Greenshot's help page names OneDrive and Dropbox as the usual ones. Dropbox can save screenshots for you, and you can turn that off in its settings. OneDrive had the same option, but Microsoft has removed it.
- **Your keyboard has its own software.** Some programs for keyboards and mice can give the key another job. Look there for Print Screen.
- **It's a laptop.** The key may only work together with [[Fn]].
- **Nothing helps.** Choose another key. In OddSnap, [[F1]] to [[F24]] can also be used by themselves, and the normal [[Alt+Shift+S]] is already set.

## Should you change it at all?

If you only need a quick picture now and then, you can leave it. Snipping Tool is already there, and it can draw, copy text, and record. Changing the key is worth it when you have a tool you like better, or when you miss the old way of copying the whole screen with one press.

## Questions

### What does Print Screen do when the switch is off?

It copies the whole screen. No file is made, so paste it with [[Ctrl+V]]. To get a file at once, use [[Win+PrtSc]]. All the keys are in [how to take a screenshot on Windows 11](/blog/screenshot-windows-11/).

### Does this work for ShareX and Greenshot?

The switch frees the key for any app. Greenshot's help page gives these same steps and says to restart Greenshot after. If your app doesn't pick up the key, set it again in the app's own shortcut settings. If you're still choosing an app, here are [the ShareX alternatives](/blog/sharex-alternatives/).

### Can I remove Snipping Tool instead?

You don't have to. With the switch off it no longer reacts to the key, and it stays there for when you need it.

## Sources

- [Keyboard shortcuts in Windows, Microsoft](https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec)
- [Getting Print Screen to work, Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/5891243/getting-print-screen-to-work)
- [My PrntScreen key no longer works, Greenshot](https://getgreenshot.org/faq/my-prntscreen-key-no-longer-works-with-greenshot/)
- [Save screenshots to OneDrive, Microsoft](https://support.microsoft.com/en-us/onedrive/save-screenshots-to-onedrive-automatically)
