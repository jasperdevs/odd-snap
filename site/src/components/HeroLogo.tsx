import { useEffect, useState } from "react";
import { Pixels } from "./PixelIcons";

// The name and the little camera share one grid: every pixel is --p wide, and nothing ever moves by less than one.
const colors = { w: "#ffffff", k: "#081536", y: "#ffd23f", b: "#7fb1f5", c: "#3f7fe6", h: "#ffffff" };
const inverted = { ...colors, w: "#081536", k: "#ffffff" };

// Each letter is 3 by 4 blocks of 4 pixels, with half a block between them, so the next letter is 14 pixels further.
const NEXT = 14;
const letters = { o: "www w.w w.w www", d: "ww. w.w w.w ww.", s: "www w.. ..w www", n: "ww. w.w w.w w.w", a: "www w.w www w.w", p: "www w.w www w.." };
const name = Array.from({ length: 16 }, (_, y) =>
  [..."oddsnap"]
    .map((letter) => letters[letter as keyof typeof letters].split(" ")[y >> 2].replace(/./g, "$&$&$&$&"))
    .join(".."),
);

// All frames stand on the bottom row of a 16 by 14 canvas.
const body = [
  "....wwww........",
  "...wwwwww..yy...",
  "..wwwwwwwwwwww..",
  ".wwwwwwwwwwwwww.",
  ".wwwkkkkwwwwwww.",
  ".wwkkbbkkwwkkww.",
  ".wwkbhhckwwkkww.",
  ".wwkbhcckwwwwww.",
  ".wwkkcckkhhhhkw.",
  ".wwwkkkkwwkkkww.",
  "..wwwwwwwwwwww..",
  "...yy......yy...",
];
const empty = "................";
const change = (rows: Record<number, string>) => [empty, empty, ...body.map((row, i) => rows[i] ?? row)];

const frames = {
  stand: change({}),
  blink: change({ 5: ".wwkkbbkkwwwwww." }),
  // The button is down, and the lens lights up.
  snap: change({ 1: "...wwwwww.......", 5: ".wwkhhhhkwwwwww.", 6: ".wwkhhhhkwwkkww.", 7: ".wwkhhhhkwwwwww.", 8: ".wwkhhhhkwwwwkw." }),
  crouch: [
    empty,
    empty,
    empty,
    empty,
    "...wwwwww..yy...",
    ".wwwwwwwwwwwwww.",
    "wwwwkkkkwwwwwwww",
    "wwwkkbbkkwwwwwww",
    "wwwkbhhckwwkkwww",
    "wwwkbhcckwwwwwww",
    "wwwkkcckkwkkkkww",
    "wwwwkkkkwwwwwwww",
    ".wwwwwwwwwwwwww.",
    "...yy......yy...",
  ],
  jump: [
    ".....wwww.......",
    "....wwwwww.yy...",
    "..wwwwwwwwwwww..",
    "..wwwwwwwwwwww..",
    "..wwkkkkwwwwww..",
    "..wkkbbkkwwkkw..",
    "..wkbhhckwwkkw..",
    "..wkbhcckwwwww..",
    "..wkkcckkwwwww..",
    "..wwkkkkwwkkww..",
    "..wwwwwwwwkkww..",
    "..wwwwwwwwwwww..",
    "...wwwwwwwwww...",
    "....yy....yy....",
  ],
};

type Step = { frame: keyof typeof frames; x: number; y: number; ms: number };

const ARC = [3, 6, 7, 8, 8, 7, 6, 3];

/** One jump: crouch, whole pixels through the air, and down on the other side. */
function hop(from: number, to: number): Step[] {
  return [
    { frame: "crouch", x: from, y: 0, ms: 170 },
    ...ARC.map((y, i): Step => ({ frame: y > 3 ? "jump" : "stand", x: from + Math.round(((to - from) * (i + 1)) / (ARC.length + 1)), y, ms: 70 })),
    { frame: "crouch", x: to, y: 0, ms: 130 },
  ];
}

const wait = (x: number, ms: number): Step[] => [{ frame: "stand", x, y: 0, ms }];
const blink = (x: number): Step[] => [{ frame: "blink", x, y: 0, ms: 130 }];
const snap = (x: number): Step[] => [{ frame: "snap", x, y: 0, ms: 160 }];

// It stands on the a, hops to the p and back, then over the n to the s, which are the letters with a flat top.
const A = 5 * NEXT - 2;
const P = A + NEXT;
const S = A - 2 * NEXT;
const loop: Step[] = [
  ...wait(A, 1400), ...blink(A), ...wait(A, 700),
  ...hop(A, A), ...hop(A, A), ...wait(A, 900), ...blink(A), ...wait(A, 500),
  ...hop(A, P), ...wait(P, 900), ...snap(P), ...wait(P, 900),
  ...hop(P, A), ...wait(A, 250), ...hop(A, S), ...wait(S, 800), ...blink(S), ...wait(S, 120), ...blink(S), ...wait(S, 700),
  ...hop(S, A), ...wait(A, 500), ...snap(A),
];

/** Just the logo: white for dark backgrounds, or dark for light ones. */
export const Odd = ({ dark, size = 32 }: { dark: boolean; size?: number }) => <Pixels rows={body} colors={dark ? inverted : colors} size={size} />;

/** The logo on top of its name. It stands still when motion is turned off. */
export default function HeroLogo() {
  const [index, setIndex] = useState(0);
  const step = loop[index];

  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const timer = setTimeout(() => setIndex((index + 1) % loop.length), loop[index].ms);
    return () => clearTimeout(timer);
  }, [index]);

  return (
    <h1 className="relative w-[calc(var(--p)*96)] pt-[calc(var(--p)*12)] [--p:3px] sm:[--p:5px] [filter:drop-shadow(var(--p)_var(--p)_0_#081536)]" aria-label="OddSnap">
      <span className="absolute left-0" style={{ top: `calc(var(--p) * ${-2 - step.y})`, left: `calc(var(--p) * ${step.x})` }}>
        <Pixels rows={frames[step.frame]} colors={colors} size="calc(var(--p) * 16)" />
      </span>
      <Pixels rows={name} colors={colors} size="calc(var(--p) * 96)" />
    </h1>
  );
}
