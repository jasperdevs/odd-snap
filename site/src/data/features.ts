type Feature = { title: string; desc: string; alt: string } & ({ img: string; still?: string; demo?: never } | { demo: true; img?: never; still?: never });
type FeatureGroup = { name: string; features: Feature[] };

export const featureGroups: FeatureGroup[] = [
  {
    name: "capture",
    features: [
      { title: "hide private info", desc: "type the words you never want to show, or let it find emails, phone numbers, and keys by itself. they're blacked out before a screenshot is copied, saved, or uploaded. very small text can be missed, so take a quick look.", demo: true, alt: "An account page being captured. In the screenshot, the name, email address, phone number, street and key are blacked out." },
      { title: "any area", desc: "drag over what you want. the whole screen and the last area you took can have shortcuts too, and there is a delay if you need time.", img: "select", alt: "An area of a page being selected" },
      { title: "any window", desc: "point at a window and click. it finds the edges for you.", img: "window", alt: "A whole window highlighted, ready to capture" },
      { title: "any shape", desc: "draw around something to capture just that, or grow a selection out from its center.", img: "freeform", alt: "A freehand selection drawn around one row of a page" },
      { title: "scrolling capture", desc: "select an area and scroll. everything you pass is joined into one very long screenshot.", img: "scrolling", alt: "A page being captured while it scrolls, next to the finished screenshot of the whole page" },
      { title: "record", desc: "gif, mp4, webm, or mkv, with your microphone, desktop sound, and webcam. pause whenever you like.", img: "recording", alt: "A recording with stop, pause and discard buttons, and a camera picture in the corner" },
      { title: "pick a format as you go", desc: "choose the format right before you record. gif works right away, and ffmpeg for video installs in one click.", img: "format", alt: "Buttons for GIF, MP4, WebM and MKV at the top of the screen" },
      { title: "show clicks and keys", desc: "every click gets a ring, and your shortcuts show up at the bottom. handy for tutorials, and off until you want it.", img: "clicks-keys", alt: "A ring around a click, and the shortcut Ctrl + C at the bottom of a recording" },
      { title: "trim", desc: "drag the ends to cut a recording, or have the same amount cut off every time.", img: "trim", alt: "A recording with handles at its start and end" },
      { title: "copy text", desc: "copy the text out of anything on your screen, and translate it on your pc or with google.", img: "ocr", alt: "A window with text read from the screen and its French translation" },
      { title: "qr codes", desc: "drag over a qr code or barcode to copy what's in it.", img: "qr", alt: "A poster with a QR code, and a message that its link was copied" },
      { title: "color picker", desc: "zoom in on any pixel and copy its color.", img: "color-picker", alt: "A magnifier showing the color under the pointer" },
      { title: "stickers", desc: "cut the subject out of its background on your own pc, with an outline and shadow.", img: "stickers", alt: "A photo of a dog, and a preview of the same dog cut out as a sticker" },
    ],
  },
  {
    name: "draw",
    features: [
      { title: "steps and arrows", desc: "number things, circle them, highlight them, and point at them. everything can be moved or undone.", img: "steps", alt: "Numbered steps, a highlight, a circle and an arrow drawn on a page" },
      { title: "shapes and lines", desc: "boxes, circles, lines, curved arrows, and freehand drawing, with an eraser for mistakes.", img: "shapes", alt: "A box, a circle, a curved arrow, a drawn line and an underline on a page" },
      { title: "text", desc: "any font you have installed, with outline, shadow, and background.", img: "text", alt: "Text in different fonts and colors, with its formatting bar" },
      { title: "black out and blur", desc: "cover secrets for good. what you black out is gone from the picture, not just hidden behind a box.", img: "blackout", alt: "Two lines of a page blacked out and one blurred" },
      { title: "spotlight", desc: "darken everything except what matters.", img: "spotlight", alt: "One row of a page stays bright while the rest is dark" },
      { title: "magnifier", desc: "blow up a detail right where people should look.", img: "magnifier", alt: "A round magnifier showing a sunflower larger" },
      { title: "emoji", desc: "stamp any emoji, at any size.", img: "emoji", alt: "A party popper, a smiley and a bird placed on a page" },
      { title: "ruler", desc: "measure anything in pixels.", img: "ruler", alt: "Two measured lines with their lengths in pixels" },
      { title: "cut out", desc: "drag over a part you don't need. it's removed, and the rest closes up.", img: "cut-out", alt: "An order summary with four rows marked, and the same summary without them" },
      { title: "editor", desc: "open any screenshot again to draw, crop, or zoom in. it keeps its full size.", img: "editor", alt: "The editor window with a drawing toolbar, zoom, close and save buttons" },
      { title: "backgrounds and frames", desc: "soft colors, pixel hills, your wallpaper, or colors picked to match. add a window, browser, or photo frame, by hand or on every screenshot.", img: "backgrounds", still: "backgrounds-still", alt: "The same screenshot on different backgrounds and in different frames" },
      { title: "rotate and combine", desc: "turn or flip a picture, change its size, and put other pictures on top or next to it.", img: "combine", alt: "The editor with a photo placed on top of a screenshot" },
    ],
  },
  {
    name: "keep and share",
    features: [
      { title: "preview", desc: "every capture pops up in the corner. copy it, edit it, share it, or drag it into another app.", img: "preview", alt: "A preview of a screenshot with buttons on it" },
      { title: "pin on top", desc: "keep a capture above your other windows. scroll to resize it, and hold ctrl to make it see-through.", img: "pinned", alt: "A screenshot floating above another window" },
      { title: "smart search", desc: "type any words from a screenshot and find it again, even with typos.", img: "search", alt: "Capture history searched for tirp, showing every trip screenshot" },
      { title: "recent captures", desc: "a small window with your latest captures, ready to copy again.", img: "recent", alt: "The recent captures window" },
      { title: "history", desc: "everything you capture stays here: pictures, text, recordings, colors, stickers, and qr codes.", img: "saved", still: "saved-still", alt: "The history page going through pictures, text, recordings, colors, stickers and codes" },
      { title: "file names", desc: "name files by date, app, or size, and sort them into a folder for each month.", img: "file-names", alt: "Settings for the save folder and the file name" },
      { title: "open in ai tools", desc: "send a capture to chatgpt, claude, or gemini. it's copied and ready to paste. google lens needs a link, so that one uploads it first.", img: "open-in", alt: "A capture's menu with ChatGPT, Claude, Gemini and Google Lens" },
      { title: "uploads", desc: "21 places to upload to, from imgur and google drive to your own server. or leave it off.", img: "uploads", alt: "The list of upload services" },
    ],
  },
  {
    name: "make it yours",
    features: [
      { title: "tools and shortcuts", desc: "turn off what you don't use, drag the rest into order, and give anything a shortcut.", img: "tools", alt: "The list of tools with shortcuts and switches" },
      { title: "preview buttons", desc: "decide which buttons the preview has and where they sit.", img: "buttons", alt: "Buttons being arranged on a preview" },
      { title: "sounds and backup", desc: "pick a sound pack or your own sounds, and move your settings to another pc.", img: "sounds", alt: "Settings for sounds, and for backing up settings" },
      { title: "looks like windows", desc: "dark or light, in your accent color and your language. 40 languages are included.", img: "settings", alt: "The settings window" },
    ],
  },
];

export const allFeatures = featureGroups.flatMap((group) => group.features);
