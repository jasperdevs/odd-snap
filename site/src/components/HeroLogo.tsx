import { Pixels } from "./PixelIcons";

// The name is drawn on a grid: every pixel is --p wide.
const colors = { w: "#ffffff", k: "#081536" };

// Each letter is 3 by 4 blocks of 4 pixels, with half a block between them.
const letters = { o: "www w.w w.w www", d: "ww. w.w w.w ww.", s: "www w.. ..w www", n: "ww. w.w w.w w.w", a: "www w.w www w.w", p: "www w.w www w.." };
const name = Array.from({ length: 16 }, (_, y) =>
  [..."oddsnap"]
    .map((letter) => letters[letter as keyof typeof letters].split(" ")[y >> 2].replace(/./g, "$&$&$&$&"))
    .join(".."),
);

// The OddSnap logo: a ring with a corner inside it.
const logo = [
  "...wwww...",
  "..wwwwww..",
  ".ww....ww.",
  "ww..ww.ww.",
  "ww..w...ww",
  "ww..w...ww",
  "ww..wwwww.",
  ".ww....ww.",
  "..wwwwww..",
  "...www....",
];

/** The logo: dark, for light backgrounds, or white. */
export const Logo = ({ dark, size = 30 }: { dark: boolean; size?: number }) => <Pixels rows={logo} colors={{ w: dark ? colors.k : colors.w }} size={size} />;

/** The name, in pixels. */
export default function HeroLogo() {
  return (
    <h1 className="w-[calc(var(--p)*96)] [--p:3px] sm:[--p:5px] [filter:drop-shadow(var(--p)_var(--p)_0_#081536)]" aria-label="OddSnap">
      <Pixels rows={name} colors={colors} size="calc(var(--p) * 96)" />
    </h1>
  );
}
