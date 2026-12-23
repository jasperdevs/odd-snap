import { LOGO } from "./Logo";

const BLUE = "#0b2fb8", WHITE = "#fff";

function sticker(size: number, color: string, logo: string) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const g = canvas.getContext("2d")!;
  const disc = (r: number, fill: string) => {
    g.beginPath();
    g.arc(size / 2, size / 2, size * r, 0, Math.PI * 2);
    g.fillStyle = fill;
    g.fill();
  };
  // White around it like a cut out sticker, and a thin blue line so two white ones stay apart.
  disc(0.5, BLUE);
  disc(0.488, WHITE);
  disc(0.445, color);
  g.setTransform(size / 730, 0, 0, size / 730, size / 2, size / 2);
  g.translate(-256, -256);
  g.fillStyle = logo;
  g.fill(new Path2D(LOGO), "evenodd");
  return canvas;
}

/** The logo as a round sticker this many pixels wide, white on blue twice as often as the other way around. */
export function makeStickers(size: number) {
  const blue = sticker(size, BLUE, WHITE);
  return [blue, sticker(size, WHITE, BLUE), blue];
}
