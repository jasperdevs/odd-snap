import { t, type Key } from "../i18n";

type Feature = { id: string } & ({ img: string; still?: never; ms?: never; demo?: never } | { img: string; /** For animations: a picture to show while it is not playing, and how long it takes. */ still: string; ms: number; demo?: never } | { demo: true; img?: never; still?: never; ms?: never });
type FeatureGroup = { name: Key; features: Feature[] };

export const featureGroups: FeatureGroup[] = [
  {
    name: "g.capture",
    features: [
      { id: "scrolling", img: "scrolling", still: "scrolling-still", ms: 5950 },
      { id: "ocr", img: "ocr" },
      { id: "private", demo: true },
      { id: "select", img: "select", still: "select-still", ms: 3130 },
      { id: "window", img: "window" },
      { id: "stickers", img: "stickers" },
      { id: "sticker-editor", img: "sticker-editor", still: "sticker-editor-still", ms: 7350 },
      { id: "color-picker", img: "color-picker", still: "color-picker-still", ms: 5220 },
      { id: "qr", img: "qr" },
      { id: "freeform", img: "freeform", still: "freeform-still", ms: 3740 },
    ],
  },
  {
    name: "g.draw",
    features: [
      { id: "steps", img: "steps", still: "steps-still", ms: 5530 },
      { id: "blackout", img: "blackout", still: "blackout-still", ms: 4360 },
      { id: "text", img: "text" },
      { id: "editor", img: "editor" },
      { id: "change-later", img: "change-later", still: "change-later-still", ms: 6750 },
      { id: "backgrounds", img: "backgrounds", still: "backgrounds-still", ms: 9000 },
      { id: "spotlight", img: "spotlight", still: "spotlight-still", ms: 3230 },
      { id: "magnifier", img: "magnifier" },
      { id: "shapes", img: "shapes" },
      { id: "cut-out", img: "cut-out", still: "cut-out-still", ms: 4260 },
      { id: "hand-drawn", img: "hand-drawn", still: "hand-drawn-still", ms: 5180 },
      { id: "combine", img: "combine" },
      { id: "emoji", img: "emoji" },
      { id: "ruler", img: "ruler" },
    ],
  },
  {
    name: "g.record",
    features: [
      { id: "recording", img: "recording", still: "recording-still", ms: 5600 },
      { id: "edit-recording", img: "edit-recording", still: "edit-recording-still", ms: 7910 },
      { id: "captions", img: "captions", still: "captions-still", ms: 6000 },
      { id: "clicks-keys", img: "clicks-keys", still: "clicks-keys-still", ms: 5250 },
      { id: "format", img: "format" },
    ],
  },
  {
    name: "g.keep",
    features: [
      { id: "preview", img: "preview" },
      { id: "saved", img: "saved", still: "saved-still", ms: 10800 },
      { id: "search", img: "search", still: "search-still", ms: 4620 },
      { id: "pinned", img: "pinned", still: "pinned-still", ms: 4660 },
      { id: "uploads", img: "uploads" },
      { id: "file-names", img: "file-names" },
      { id: "smaller", img: "smaller" },
      { id: "recent", img: "recent" },
      { id: "open-in", img: "open-in" },
    ],
  },
  {
    name: "g.yours",
    features: [
      { id: "settings", img: "settings" },
      { id: "tools", img: "tools" },
      { id: "buttons", img: "buttons" },
      { id: "sounds", img: "sounds" },
    ],
  },
];

export const allFeatures = featureGroups.flatMap((group) => group.features);

/** A feature's title (t), description (d), or what its picture shows (a). */
export const featureText = (feature: Feature, part: "t" | "d" | "a") => t(`f.${feature.id}.${part}` as Key);
