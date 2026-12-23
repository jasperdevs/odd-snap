import { t, type Key } from "../i18n";

/** Each has a picture with its id as the name. An animated one takes some milliseconds, and also has a still picture, for while it is paused. */
export type Feature = { id: string; ms?: number };

const still = (id: string): Feature => ({ id });
const animated = (id: string, ms: number): Feature => ({ id, ms });

export const featureGroups: { name: Key; features: Feature[] }[] = [
  {
    name: "g.capture",
    features: [
      animated("select", 4945), still("window"), animated("freeform", 3885), animated("scrolling", 4430), still("ocr"), animated("private", 3740),
      animated("stickers", 3640), animated("sticker-editor", 4000), animated("color-picker", 4950), still("qr"),
    ],
  },
  {
    name: "g.draw",
    features: [
      still("editor"), animated("steps", 4695), animated("blackout", 5480), still("text"), animated("change-later", 4795), animated("backgrounds", 6500), animated("spotlight", 2600),
      still("magnifier"), still("shapes"), animated("cut-out", 2600), animated("hand-drawn", 3710), still("combine"), still("emoji"), still("ruler"),
    ],
  },
  {
    name: "g.record",
    features: [animated("recording", 4680), animated("edit-recording", 6270), animated("captions", 5460), animated("clicks-keys", 5040), still("format")],
  },
  {
    name: "g.keep",
    features: [
      still("preview"), still("saved"), animated("search", 3950), animated("pinned", 4010), still("uploads"), still("file-names"),
      still("smaller"), still("recent"), still("open-in"),
    ],
  },
  {
    name: "g.yours",
    features: [still("settings"), still("tools"), still("buttons"), still("sounds")],
  },
];

export const highlights = ["scrolling", "private", "backgrounds", "change-later", "captions"]
  .map((id) => featureGroups.flatMap((group) => group.features).find((feature) => feature.id === id)!);

/** How long the slideshow stays on a feature: until its animation is done, and a very short one plays twice. */
export const showFor = ({ ms = 4500 }: Feature) => (ms < 3500 ? ms * 2 : ms);

/** A feature's title (t) or description (d). */
export const featureText = (feature: Feature, part: "t" | "d") => t(`f.${feature.id}.${part}` as Key);
