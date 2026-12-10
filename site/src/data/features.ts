type Feature = { title: string; desc: string; alt: string } & ({ img: string; still?: never; ms?: never; demo?: never } | { img: string; /** For animations: a picture to show while it is not playing, and how long it takes. */ still: string; ms: number; demo?: never } | { demo: true; img?: never; still?: never; ms?: never });
type FeatureGroup = { name: string; features: Feature[] };

export const featureGroups: FeatureGroup[] = [
  {
    name: "capture",
    features: [
      { title: "scrolling capture", desc: "select an area and scroll, or hold the down key and oddsnap scrolls for you until the page ends. everything you pass is joined into one very long screenshot.", img: "scrolling", still: "scrolling-still", alt: "A page scrolling by while the long screenshot next to it grows", ms: 5950 },
      { title: "copy text", desc: "copy the text out of anything on your screen, and translate it on your pc or with google.", img: "ocr", alt: "A window with text read from the screen and its French translation" },
      { title: "hide private info", desc: "type the words you never want to show, or let it find emails, phone numbers, and keys by itself. they're blacked out before a screenshot is copied, saved, or uploaded. very small text can be missed, so take a quick look.", demo: true, alt: "An account page being captured. In the screenshot, the name, email address, phone number, street and key are blacked out." },
      { title: "any area", desc: "drag over what you want. the whole screen and the last area you took can have shortcuts too, and there is a delay if you need time.", img: "select", still: "select-still", alt: "An area of a page being selected", ms: 3130 },
      { title: "any window", desc: "point at a window and click. it finds the edges for you and keeps the rounded corners see-through. turn the mouse wheel to take just a part of it, like a pane or a button.", img: "window", alt: "A whole window highlighted, ready to capture" },
      { title: "stickers", desc: "cut the subject out of its background on your own pc, with an outline and shadow. it takes about a second, and there is nothing else to install.", img: "stickers", alt: "A photo of a dog, and a preview of the same dog cut out as a sticker" },
      { title: "sticker editor", desc: "did it miss a spot or keep too much? open the sticker and brush parts back in, or erase them.", img: "sticker-editor", still: "sticker-editor-still", alt: "A sticker of a dog in an editor. The missing collar is brushed back in, and leftover grass is erased", ms: 7350 },
      { title: "color picker", desc: "zoom in on any pixel and copy its color.", img: "color-picker", still: "color-picker-still", alt: "A magnifier moving over a picture, showing the color under the pointer", ms: 5220 },
      { title: "qr codes", desc: "drag over a qr code or barcode to copy what's in it.", img: "qr", alt: "A poster with a QR code, and a message that its link was copied" },
      { title: "any shape", desc: "draw around something to capture just that, or grow a selection out from its center.", img: "freeform", still: "freeform-still", alt: "A freehand selection being drawn around one row of a page", ms: 3740 },
    ],
  },
  {
    name: "draw",
    features: [
      { title: "steps and arrows", desc: "number things, circle them, highlight them, and point at them. everything can be moved or undone.", img: "steps", still: "steps-still", alt: "Numbered steps, a highlight, an arrow and a note being added to a page", ms: 5530 },
      { title: "black out and blur", desc: "cover secrets for good. what you black out is gone from the picture, not just hidden behind a box.", img: "blackout", still: "blackout-still", alt: "Two lines of a page being blacked out, and one blurred", ms: 4360 },
      { title: "text", desc: "any font you have installed, with outline, shadow, and background.", img: "text", alt: "Text in different fonts and colors, with its formatting bar" },
      { title: "editor", desc: "open any screenshot again to draw, crop, or zoom in. then copy it, print it, or save it, also as a pdf whose text can be searched and copied.", img: "editor", alt: "The editor window with a drawing toolbar, zoom, close and save buttons" },
      { title: "change it later", desc: "open a saved screenshot again and everything you drew can still be moved, recolored, or removed. what you black out is gone for good.", img: "change-later", still: "change-later-still", alt: "An arrow on a saved screenshot being moved, aimed somewhere else and recolored, and a text being removed", ms: 6750 },
      { title: "backgrounds and frames", desc: "soft colors, pixel hills, your wallpaper, or colors picked to match. add a window, browser, or photo frame, by hand or on every screenshot.", img: "backgrounds", still: "backgrounds-still", alt: "The same screenshot on different backgrounds and in different frames", ms: 9000 },
      { title: "spotlight", desc: "darken everything except what matters.", img: "spotlight", still: "spotlight-still", alt: "A row of a page being picked, which darkens everything else", ms: 3230 },
      { title: "magnifier", desc: "blow up a detail right where people should look.", img: "magnifier", alt: "A round magnifier showing a sunflower larger" },
      { title: "shapes and lines", desc: "boxes, circles, lines, curved arrows, and freehand drawing, with an eraser for mistakes.", img: "shapes", alt: "A box, a circle, a curved arrow, a drawn line and an underline on a page" },
      { title: "cut out", desc: "drag over a part you don't need. it's removed, and the rest closes up.", img: "cut-out", still: "cut-out-still", alt: "Four rows of an order summary being marked and removed", ms: 4260 },
      { title: "hand-drawn style", desc: "arrows, lines, boxes, and circles that look like you drew them with a pen.", img: "hand-drawn", still: "hand-drawn-still", alt: "A box, a circle, an arrow and a line in a hand-drawn style being added to a page", ms: 5180 },
      { title: "rotate and combine", desc: "turn or flip a picture, change its size, and put other pictures on top or next to it.", img: "combine", alt: "The editor with a photo placed on top of a screenshot" },
      { title: "emoji", desc: "stamp any emoji, at any size.", img: "emoji", alt: "A party popper, a smiley and a bird placed on a page" },
      { title: "ruler", desc: "measure anything in pixels.", img: "ruler", alt: "Two measured lines with their lengths in pixels" },
    ],
  },
  {
    name: "record",
    features: [
      { title: "record your screen", desc: "gif, mp4, webm, or mkv, with your microphone, desktop sound, and webcam. pause whenever you like.", img: "recording", still: "recording-still", alt: "Steps being written during a recording, with stop, pause and discard buttons and a camera picture in the corner", ms: 5600 },
      { title: "edit recordings", desc: "the editor opens when you stop recording. cut the ends, take out parts in the middle, and speed through the boring bits. or turn it off and have recordings saved right away.", img: "edit-recording", still: "edit-recording-still", alt: "A recording being split, with one part taken out and another made twice as fast", ms: 7910 },
      { title: "captions", desc: "oddsnap writes down what is said and puts it in the video. it happens on your pc, and you can correct every word. the first time it downloads a 60 mb speech model.", img: "captions", still: "captions-still", alt: "Captions on a recording, next to a list where they can be corrected", ms: 6000 },
      { title: "show clicks and keys", desc: "every click gets a ring, and your shortcuts show up at the bottom. handy for tutorials, and off until you want it.", img: "clicks-keys", still: "clicks-keys-still", alt: "Rings around two clicks, and the shortcuts Ctrl + C and Ctrl + V at the bottom of a recording", ms: 5250 },
      { title: "pick a format as you go", desc: "choose the format right before you record. gif works right away, and ffmpeg for video installs in one click.", img: "format", alt: "Buttons for GIF, MP4, WebM and MKV at the top of the screen" },
    ],
  },
  {
    name: "keep and share",
    features: [
      { title: "preview", desc: "every capture pops up in the corner. copy it, edit it, share it, or drag it into another app.", img: "preview", alt: "A preview of a screenshot with buttons on it" },
      { title: "history", desc: "everything you capture stays here: pictures, text, recordings, colors, stickers, and qr codes. click a picture, recording, or sticker to edit it.", img: "saved", still: "saved-still", alt: "The history page going through pictures, text, recordings, colors, stickers and codes", ms: 10800 },
      { title: "smart search", desc: "type any words from a screenshot and find it again, even with typos.", img: "search", still: "search-still", alt: "Capture history being searched for tirp, which finds every trip screenshot", ms: 4620 },
      { title: "pin on top", desc: "press the pin on a preview and it floats above your other windows. drag it anywhere, pull an edge or scroll to resize it, and hold ctrl while scrolling to make it see-through.", img: "pinned", still: "pinned-still", alt: "A pinned screenshot being moved and resized above another window", ms: 4660 },
      { title: "uploads", desc: "21 places to upload to, from imgur and google drive to your own server. or leave it off.", img: "uploads", alt: "The list of upload services" },
      { title: "file names", desc: "name files by date, app, or size, and sort them into a folder for each month. save as png, jpeg, bmp, or webp, which loses nothing and is smaller than png.", img: "file-names", alt: "Settings for the save folder and the file name" },
      { title: "fit a size limit", desc: "too big to send? pick a size, like 10 mb, and get a copy that fits. it can also happen by itself.", img: "smaller", alt: "A window that asks how large a recording may be" },
      { title: "recent captures", desc: "a small window with your latest captures, ready to copy again.", img: "recent", alt: "The recent captures window" },
      { title: "open in ai tools", desc: "send a capture to chatgpt, claude, or gemini. it's copied and ready to paste. google lens needs a link, so that one uploads it first.", img: "open-in", alt: "A capture's menu with ChatGPT, Claude, Gemini and Google Lens" },
    ],
  },
  {
    name: "make it yours",
    features: [
      { title: "modern windows 11 design", desc: "it looks like it came with windows: dark or light, in your accent color and your language. 40 languages are included.", img: "settings", alt: "The settings window twice: dark and in English, light and in Japanese" },
      { title: "tools and shortcuts", desc: "turn off what you don't use, drag the rest into order, and give anything a shortcut.", img: "tools", alt: "The list of tools with shortcuts and switches" },
      { title: "preview buttons", desc: "pick from 16 buttons, like upload, print, or copy text, and drag them where you want.", img: "buttons", alt: "Buttons being arranged on a preview" },
      { title: "sounds and backup", desc: "pick a sound pack or your own sounds, and move your settings to another pc.", img: "sounds", alt: "Settings for sounds, and for backing up settings" },
    ],
  },
];

export const allFeatures = featureGroups.flatMap((group) => group.features);
