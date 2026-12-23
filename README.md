<p align="center">
  <img src="assets/banner.webp" alt="OddSnap, a free screenshot tool for Windows" width="100%" />
</p>

<p align="center">
  Take, edit, and share screenshots, record your screen, and do a lot more.
  <br />
  Free and open source, with a modern Windows 11 design. No account, no ads.
</p>

<h3 align="center">
  <a href="https://github.com/jasperdevs/odd-snap/releases/latest">Download</a>
  <span> · </span>
  <a href="https://getoddsnap.com/">Website</a>
  <span> · </span>
  <a href="#features">Features</a>
  <span> · </span>
  <a href="https://github.com/jasperdevs/odd-snap/issues">Report a problem</a>
</h3>

<p align="center">
  <a href="https://github.com/jasperdevs/odd-snap/releases/latest"><img src="https://img.shields.io/github/v/release/jasperdevs/odd-snap?style=flat&label=version&color=0b2fb8" alt="Latest version" /></a>
  <a href="https://github.com/jasperdevs/odd-snap/releases"><img src="https://img.shields.io/github/downloads/jasperdevs/odd-snap/total?style=flat&label=downloads&color=0b2fb8" alt="Downloads" /></a>
  <a href="https://github.com/jasperdevs/odd-snap/stargazers"><img src="https://img.shields.io/github/stars/jasperdevs/odd-snap?style=flat&label=stars&color=0b2fb8" alt="Stars" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-0b2fb8?style=flat" alt="GPL-3.0 license" /></a>
</p>

<p align="center">
  <img src="assets/readme-demo.webp" alt="A tour of OddSnap: taking a screenshot, capturing a whole page, drawing on it, hiding private info, adding a background, and recording the screen" width="100%" />
</p>

## Install

Get the installer or a portable copy from the [latest release](https://github.com/jasperdevs/odd-snap/releases/latest), or use winget:

```powershell
winget install --id JasperDevs.OddSnap -e
```

Works on Windows 10 (version 2004 or newer) and Windows 11, on x64, ARM64 and x86. GIF recording works right away. MP4, WebM and MKV need [FFmpeg](https://ffmpeg.org/download.html), which OddSnap can install for you.

## Features

<details>
<summary><strong>Capture</strong></summary>
<br />
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/scrolling.webp" alt="A page scrolling by while the long screenshot next to it grows" width="100%" />
      <p><strong>Scrolling capture</strong><br />Select an area and scroll, or hold the Down key and OddSnap scrolls for you until the page ends. Everything you pass is joined into one very long screenshot.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/ocr.webp" alt="Text copied from the screen, with its Spanish translation" width="100%" />
      <p><strong>Copy text</strong><br />Copy the text out of anything on your screen, and translate it on your PC or with Google.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/private.webp" alt="An account page where the name, email address, phone number, address, card and key get blacked out" width="100%" />
      <p><strong>Hide private info</strong><br />Type the words you never want to show, or let it find emails, phone numbers, and keys by itself. They're blacked out before a screenshot is copied, saved, or uploaded. Very small text can be missed, so take a quick look.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/select.webp" alt="A chart being selected, and the preview of the screenshot" width="100%" />
      <p><strong>Any area</strong><br />Drag over what you want. The whole screen and the last area you took can have shortcuts too, and there is a delay if you need time.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/window.webp" alt="A whole window highlighted, ready to capture" width="100%" />
      <p><strong>Any window</strong><br />Point at a window and click. It finds the edges for you and keeps the rounded corners see-through. Turn the mouse wheel to take just a part of it, like a pane or a button.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/stickers.webp" alt="A photo of a dog, and the same dog cut out as a sticker" width="100%" />
      <p><strong>Stickers</strong><br />Cut the subject out of its background on your own PC, with an outline and shadow. It takes about a second, and there is nothing else to install.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/sticker-editor.webp" alt="A sticker of a dog in an editor, where parts are brushed back in and erased" width="100%" />
      <p><strong>Sticker editor</strong><br />Did it miss a spot or keep too much? Open the sticker and brush parts back in, or erase them.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/color-picker.webp" alt="A magnifier moving over a picture, showing the color under the pointer" width="100%" />
      <p><strong>Color picker</strong><br />Zoom in on any pixel and copy its color.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/qr.webp" alt="A QR code being selected, and a message that its link was copied" width="100%" />
      <p><strong>QR codes</strong><br />Drag over a QR code or barcode to copy what's in it.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/freeform.webp" alt="A freehand selection being drawn around a dog's head" width="100%" />
      <p><strong>Any shape</strong><br />Draw around something to capture just that, or grow a selection out from its center.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/full-screen.webp" alt="The whole screen captured at once, with its preview in the corner" width="100%" />
      <p><strong>Whole screen</strong><br />One shortcut takes everything, on all your screens.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/last-area.webp" alt="The same part of a window captured again as its numbers go up" width="100%" />
      <p><strong>Same area again</strong><br />Take the exact same spot again with one shortcut.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/delay.webp" alt="A countdown while a menu gets opened, and the screenshot with the open menu" width="100%" />
      <p><strong>Delay</strong><br />Wait 3, 5, or 10 seconds, so you can open a menu first.</p>
    </td>
  </tr>
</table>
</details>

<details>
<summary><strong>Draw</strong></summary>
<br />
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/steps.webp" alt="Numbered steps and an arrow being added to a form" width="100%" />
      <p><strong>Steps and arrows</strong><br />Number things, circle them, highlight them, and point at them. Everything can be moved or undone.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/blackout.webp" alt="Private lines of an invoice being blacked out" width="100%" />
      <p><strong>Black out and blur</strong><br />Cover secrets for good. What you black out is gone from the picture, not just hidden behind a box.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/text.webp" alt="Text in three different fonts and styles" width="100%" />
      <p><strong>Text</strong><br />Any font you have installed, with outline, shadow, and background.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/editor.webp" alt="The editor with a box, an arrow and a text drawn on a chart" width="100%" />
      <p><strong>Editor</strong><br />Open any screenshot again to draw, crop, or zoom in. Then copy it, print it, or save it, also as a PDF whose text can be searched and copied.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/change-later.webp" alt="An arrow on a saved screenshot being moved and recolored" width="100%" />
      <p><strong>Change it later</strong><br />Open a saved screenshot again and everything you drew can still be moved, recolored, or removed. What you black out is gone for good.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/backgrounds.webp" alt="The same screenshot on different backgrounds and in different frames" width="100%" />
      <p><strong>Backgrounds and frames</strong><br />Soft colors, OddSnap blue, your wallpaper, or colors picked to match. Add a window, browser, or photo frame, by hand or on every screenshot.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/spotlight.webp" alt="A row of a list being picked, which darkens everything else" width="100%" />
      <p><strong>Spotlight</strong><br />Darken everything except what matters.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/magnifier.webp" alt="A round magnifier showing a number in a table larger" width="100%" />
      <p><strong>Magnifier</strong><br />Blow up a detail right where people should look.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/shapes.webp" alt="A box, a circle, a line and a curved arrow on a sketch of an app" width="100%" />
      <p><strong>Shapes and lines</strong><br />Boxes, circles, lines, curved arrows, and freehand drawing, with an eraser for mistakes.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/cut-out.webp" alt="Rows of an invoice being marked and removed" width="100%" />
      <p><strong>Cut out</strong><br />Drag over a part you don't need. It's removed, and the rest closes up.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/hand-drawn.webp" alt="A circle and an arrow in a hand-drawn style being added to a report" width="100%" />
      <p><strong>Hand-drawn style</strong><br />Arrows, lines, boxes, and circles that look like you drew them with a pen.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/combine.webp" alt="The editor with a sticker of a dog placed on top of a picture" width="100%" />
      <p><strong>Rotate and combine</strong><br />Turn or flip a picture, change its size, and put other pictures on top or next to it.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/emoji.webp" alt="Emoji placed next to chat messages" width="100%" />
      <p><strong>Emoji</strong><br />Stamp any emoji, at any size.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/ruler.webp" alt="A button being measured in pixels" width="100%" />
      <p><strong>Ruler</strong><br />Measure anything in pixels.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/your-background.webp" alt="A background that is set once, and three screenshots that all get it" width="100%" />
      <p><strong>Your own look</strong><br />Pick a background and frame once, and every screenshot gets it.</p>
    </td>
  </tr>
</table>
</details>

<details>
<summary><strong>Record</strong></summary>
<br />
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/recording.webp" alt="A form being recorded, with stop, pause and discard buttons" width="100%" />
      <p><strong>Record your screen</strong><br />GIF, MP4, WebM, or MKV, with your microphone, desktop sound, and webcam. Pause whenever you like.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/edit-recording.webp" alt="A recording being split, with one part taken out and another made twice as fast" width="100%" />
      <p><strong>Edit recordings</strong><br />The editor opens when you stop recording. Cut the ends, take out parts in the middle, and speed through the boring bits. Or turn it off and have recordings saved right away.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/captions.webp" alt="Captions on a recording, next to a list where they can be corrected" width="100%" />
      <p><strong>Captions</strong><br />OddSnap writes down what is said and puts it in the video. It happens on your PC, and you can correct every word. The first time it downloads a 60 MB speech model.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/clicks-keys.webp" alt="Rings around clicks, and the shortcut Ctrl + C at the bottom of a recording" width="100%" />
      <p><strong>Show clicks and keys</strong><br />Every click gets a ring, and your shortcuts show up at the bottom. Handy for tutorials, and off until you want it.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/format.webp" alt="Buttons for GIF, MP4, WebM and MKV above a window" width="100%" />
      <p><strong>Pick a format as you go</strong><br />Choose the format right before you record. GIF works right away, and FFmpeg for video installs in one click.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/webcam.webp" alt="A webcam picture in different corners and sizes of a recording" width="100%" />
      <p><strong>Your webcam</strong><br />Show yourself in a corner of the video, in three sizes.</p>
    </td>
  </tr>
</table>
</details>

<details>
<summary><strong>Keep and share</strong></summary>
<br />
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/preview.webp" alt="A preview of a screenshot with buttons on it" width="100%" />
      <p><strong>Preview</strong><br />Every capture pops up in the corner. Copy it, edit it, share it, or drag it into another app.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/saved.webp" alt="The history page with pictures of earlier captures" width="100%" />
      <p><strong>History</strong><br />Everything you capture stays here: pictures, text, recordings, colors, stickers, and QR codes. Click a picture, recording, or sticker to edit it.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/search.webp" alt="Capture history being searched for a word, which finds the screenshots with it" width="100%" />
      <p><strong>Smart search</strong><br />Type any words from a screenshot and find it again, even with typos.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/pinned.webp" alt="A pinned screenshot being moved and resized above another window" width="100%" />
      <p><strong>Pin on top</strong><br />Press the pin on a preview and it floats above your other windows. Drag it anywhere, pull an edge or scroll to resize it, and hold ctrl while scrolling to make it see-through.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/uploads.webp" alt="The list of upload services" width="100%" />
      <p><strong>Uploads</strong><br />21 places to upload to, from Imgur and Google Drive to your own server. Or leave it off.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/file-names.webp" alt="Settings for the file name" width="100%" />
      <p><strong>File names</strong><br />Name files by date, app, or size, and sort them into a folder for each month. Save as PNG, JPEG, BMP, or WebP, which loses nothing and is smaller than PNG.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/smaller.webp" alt="A window that asks how large a file may be" width="100%" />
      <p><strong>Fit a size limit</strong><br />Too big to send? Pick a size, like 10 MB, and get a copy that fits. It can also happen by itself.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/recent.webp" alt="The recent captures window" width="100%" />
      <p><strong>Recent captures</strong><br />A small window with your latest captures, ready to copy again.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/open-in.webp" alt="A menu with ChatGPT, Claude, Gemini and Google Lens" width="100%" />
      <p><strong>Open in AI tools</strong><br />Send a capture to ChatGPT, Claude, or Gemini. It's copied and ready to paste. Google Lens needs a link, so that one uploads it first.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/pdf.webp" alt="An invoice saved as a PDF, with its text being selected" width="100%" />
      <p><strong>Save as PDF</strong><br />The text in it can still be selected and searched.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/office.webp" alt="The menu that puts a capture into Word, PowerPoint or Excel" width="100%" />
      <p><strong>Send to Office</strong><br />Put a capture straight into Word, PowerPoint, or Excel, if you have them installed.</p>
    </td>
  </tr>
</table>
</details>

<details>
<summary><strong>Make it yours</strong></summary>
<br />
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/settings.webp" alt="The settings window" width="100%" />
      <p><strong>Modern Windows 11 design</strong><br />It looks like it came with Windows: dark or light, in your accent color and your language. 40 languages are included.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/tools.webp" alt="The list of tools with shortcuts and switches" width="100%" />
      <p><strong>Tools and shortcuts</strong><br />Turn off what you don't use, drag the rest into order, and give anything a shortcut.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/buttons.webp" alt="Buttons being arranged on a preview" width="100%" />
      <p><strong>Preview buttons</strong><br />Pick from 16 buttons, like upload, print, or copy text, and drag them where you want.</p>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/sounds.webp" alt="Settings for sounds, and for backing up settings" width="100%" />
      <p><strong>Sounds and backup</strong><br />Pick a sound pack or your own sounds, and move your settings to another PC.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/assets/site/win-shift-s.webp" alt="The shortcut for capturing being changed to Win+Shift+S" width="100%" />
      <p><strong>Win+Shift+S</strong><br />Use the shortcut you already know to open OddSnap instead.</p>
    </td>
  </tr>
</table>
</details>

<details>
<summary><strong>Command line</strong></summary>
<br />

Everything with a shortcut can also be started from a script, a Stream Deck, or AutoHotkey. If OddSnap is not running yet, it starts first.

```powershell
OddSnap.exe capture      # choose an area
OddSnap.exe fullscreen   # the whole screen
OddSnap.exe window       # the window you are in
OddSnap.exe last         # the same area as last time
OddSnap.exe copy         # choose an area, only copy it
OddSnap.exe text         # copy text from the screen
OddSnap.exe color        # pick a color
OddSnap.exe scan         # read a QR code or barcode
OddSnap.exe sticker      # cut out a sticker
OddSnap.exe scroll       # scrolling capture
OddSnap.exe record       # start or stop recording
OddSnap.exe gif          # start or stop a GIF
OddSnap.exe pin          # pin the last capture on top
OddSnap.exe pin a.png    # pin a picture on top
OddSnap.exe pin-copied   # pin the copied picture on top
OddSnap.exe open         # choose a picture to edit
OddSnap.exe open a.png   # edit a picture
OddSnap.exe paste        # edit the copied picture
OddSnap.exe history      # open the history
OddSnap.exe settings     # open the settings
```

</details>

## Star history

<p align="center">
  <sub>OddSnap had around 300 stars before I accidentally made the repository private, which reset the count.</sub>
</p>

<p align="center">
<a href="https://star-history.com/#jasperdevs/odd-snap&Date">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=jasperdevs/odd-snap&type=Date&theme=dark&v=20261222" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=jasperdevs/odd-snap&type=Date&v=20261222" />
   <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=jasperdevs/odd-snap&type=Date&v=20261222" width="600" />
 </picture>
</a>
</p>

## License

OddSnap is open source under [GPL-3.0-or-later](LICENSE).
