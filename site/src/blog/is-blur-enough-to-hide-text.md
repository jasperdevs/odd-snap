---
title: Is blur enough to hide text in a screenshot?
description: Blurred or pixelated text can sometimes be read again. Here is how that works, when blur is fine, and what to use for passwords and numbers.
date: 2026-12-24
group: Guides
picture: blackout
---
No, not for anything that matters. Blurred and pixelated text can sometimes be worked out again, and a solid box over the text is the safe way.

For a face in the background or a messy desktop, blur is fine. For a password, a card number, or an address, it isn't.

## Why blur can be undone

Blur doesn't remove the text. It mixes the pixels together, and the result still depends on what was there before. A blurred 8 looks a little different from a blurred 3.

Nobody has to turn the blur back into sharp letters. They can guess:

1. Write a possible text in the same font and size.
2. Blur it the same way.
3. Compare it with your picture.
4. Try the next one, until one fits.

A computer does this very quickly. And the shorter the text, the fewer guesses it takes. A PIN with four digits has only 10,000 possibilities.

## Has anyone really done it?

Yes, with public tools and tests.

The security company Bishop Fox released a free tool called Unredacter in 2022. It reads pixelated text by guessing it letter by letter. Their advice is to cover text with black bars and nothing else.

The makers of the screenshot tool Greenshot tried the guessing on their own effects. They hid a number with four digits and gave the computer 2,000 numbers to choose from. With blur, it found the right one at every strength they tried. Pixelating held up only with very large blocks. Their docs recommend a filled box for short secrets.

It doesn't always work. The attacker has to know or guess the font and the size, and long text is harder. But you can't see from your picture whether it would hold, and the fonts in well-known apps are no secret.

## What about blur with extra noise?

Some apps mix random changes into the blur or the blocks. Greenshot does, and CleanShot X says the same about its pixelate tool. That is better than a plain effect, because the result can't be calculated back exactly. But Greenshot's guessing test above worked in spite of the noise.

## What to use for what

| What you hide | Use |
|---|---|
| Passwords, PINs, keys | A solid box, or leave it out of the picture |
| Card, bank, and phone numbers | A solid box |
| Names, emails, addresses | A solid box |
| Text that only distracts | Blur is fine |
| The background, to draw attention to something | Blur is fine |

Make the box longer than the text. If it ends exactly where the word ends, it tells people how long the word is. That can be enough to choose between two names.

## How to do it in OddSnap

![Black out and blur in a screenshot](blackout)

OddSnap has both tools, next to each other. **Blur** turns the area into blocks, so everything above is true for it as well. **Black out** replaces it with solid black.

1. Press [[Alt+Shift+S]], or [[Option+Shift+S]] on a Mac.
2. Choose **Black out** and drag over the text.
3. Take the screenshot.

OddSnap can keep your drawings changeable, so you can move an arrow later. That doesn't apply to what you black out: it's gone for good. If you do it later, in a picture you already saved, OddSnap asks whether to delete the original too. If you have the same words to hide every day, it can [cover them by itself](/blog/hide-private-info-in-screenshots/), always with solid black.

It's free for Windows, Mac, and Linux. You can [get it here](/downloads/).

## Other ways to get it wrong

- **A marker that isn't solid.** A highlighter or a brush that lets a little through leaves the text in the picture.
- **Black text on black** in a document. Select it, and there it is. Bishop Fox warns about this one too.
- **A box in a document.** In Word or a slide, the box is an object on top of the text. Turn it into a picture first.
- **Cropping with old software.** In 2023, Snipping Tool on Windows 11 could leave the cropped part inside the saved file. Microsoft fixed it in March of that year. Pictures cropped before then may still contain it.

## Questions

### Can I make the blur stronger instead?

It helps less than you'd think. In Greenshot's test, blur failed at every strength up to the full height of the text. If you want it stronger, you want a box.

### Is it safe to swirl the text or paint over it?

Swirling only moves the pixels around. Painting is fine if the brush is solid and nothing shows between the strokes.

### Can someone unblur a picture I sent years ago?

Possibly, if it's text and they have the picture. If a password was in there, change it.

## Sources

- [Hiding text, Greenshot](https://github.com/greenshot/greenshot/blob/main/docs/vNext/hiding-text.md)
- [Never use pixelation for redacting text, Bishop Fox](https://bishopfox.com/blog/unredacter-tool-never-pixelation)
- [CleanShot X features](https://cleanshot.com/features)
- [Microsoft fixes the "aCropalypse" bug in Snipping Tool, BleepingComputer](https://www.bleepingcomputer.com/news/microsoft/microsoft-fixes-acropalypse-privacy-bug-in-windows-11-snipping-tool/)
