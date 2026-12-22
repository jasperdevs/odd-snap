import { t, type Key } from "../i18n";

/** Each has a picture with its id as the name. An animated one also has a still picture, for while it is paused. */
export type Feature = { id: string; animated?: true };

const still = (id: string): Feature => ({ id });
const animated = (id: string): Feature => ({ id, animated: true });

export const featureGroups: { name: Key; features: Feature[] }[] = [
  {
    name: "g.capture",
    features: [
      animated("select"), still("window"), animated("freeform"), animated("scrolling"), still("ocr"), animated("private"),
      animated("stickers"), animated("sticker-editor"), animated("color-picker"), still("qr"),
    ],
  },
  {
    name: "g.draw",
    features: [
      still("editor"), animated("steps"), animated("blackout"), still("text"), animated("change-later"), animated("backgrounds"), animated("spotlight"),
      still("magnifier"), still("shapes"), animated("cut-out"), animated("hand-drawn"), still("combine"), still("emoji"), still("ruler"),
    ],
  },
  {
    name: "g.record",
    features: [animated("recording"), animated("edit-recording"), animated("captions"), animated("clicks-keys"), still("format")],
  },
  {
    name: "g.keep",
    features: [
      still("preview"), still("saved"), animated("search"), animated("pinned"), still("uploads"), still("file-names"),
      still("smaller"), still("recent"), still("open-in"),
    ],
  },
  {
    name: "g.yours",
    features: [still("settings"), still("tools"), still("buttons"), still("sounds")],
  },
];

export const highlights: Feature[] = ["scrolling", "private", "change-later", "captions"].map(animated);

/** A feature's title (t) or description (d). */
export const featureText = (feature: Feature, part: "t" | "d") => t(`f.${feature.id}.${part}` as Key);
