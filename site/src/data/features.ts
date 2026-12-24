import { t, type Key } from "../i18n";

/** Each has an animation with its id as the name, which takes some milliseconds, and a still picture for while it is paused. */
export type Feature = { id: string; ms: number };

const animated = (id: string, ms: number): Feature => ({ id, ms });

export const featureGroups: { name: Key; features: Feature[] }[] = [
  {
    name: "g.capture",
    features: [
      animated("select", 5040), animated("window", 5595), animated("freeform", 4085), animated("scrolling", 4430), animated("ocr", 6430), animated("private", 3900),
      animated("stickers", 3700), animated("sticker-editor", 3650), animated("color-picker", 4950), animated("qr", 4065),
      animated("full-screen", 4420), animated("last-area", 7300), animated("delay", 6100),
    ],
  },
  {
    name: "g.draw",
    features: [
      animated("editor", 4690), animated("steps", 4695), animated("blackout", 5480), animated("text", 4450), animated("change-later", 4695), animated("backgrounds", 7800), animated("spotlight", 2600),
      animated("magnifier", 3240), animated("shapes", 5980), animated("cut-out", 2600), animated("hand-drawn", 3710), animated("combine", 4425), animated("emoji", 4505), animated("ruler", 6150), animated("your-background", 7550),
    ],
  },
  {
    name: "g.record",
    features: [animated("recording", 4680), animated("edit-recording", 6270), animated("captions", 5460), animated("clicks-keys", 5035), animated("format", 4500), animated("webcam", 5220)],
  },
  {
    name: "g.keep",
    features: [
      animated("preview", 5880), animated("saved", 4710), animated("search", 3950), animated("pinned", 3920), animated("uploads", 4875), animated("file-names", 6220),
      animated("smaller", 6575), animated("recent", 4190), animated("open-in", 5645), animated("pdf", 5555), animated("office", 5225),
    ],
  },
  {
    name: "g.yours",
    features: [animated("settings", 9120), animated("tools", 5045), animated("buttons", 4420), animated("sounds", 6909), animated("win-shift-s", 4815), animated("commands", 5330)],
  },
];

/** All of them, by name. */
export const features = Object.fromEntries(featureGroups.flatMap((group) => group.features).map((feature) => [feature.id, feature]));

export const highlights = ["scrolling", "private", "backgrounds", "change-later", "captions"].map((id) => features[id]);

/** How long the slideshow stays on a feature: until its animation is done, and a very short one plays twice. */
export const showFor = ({ ms }: Feature) => (ms < 3500 ? ms * 2 : ms);

/** A feature's title (t) or description (d). */
export const featureText = (feature: Feature, part: "t" | "d") => t(`f.${feature.id}.${part}` as Key);
