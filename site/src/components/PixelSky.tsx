import { useEffect, useRef } from "react";

// Daytime sky (same palette as the promo art) drawn at 1/PX resolution and scaled up with crisp pixels:
// solid colour bands with ordered-dither seams and blocky clouds.
const PX = 4;
const STOPS = ["#1D55C8", "#2B68D8", "#3F7EE4", "#5C97EE", "#7FB1F5", "#A6CBF9", "#CFE3FC", "#FFFFFF"];
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

const CLOUD = [
  "....####......",
  "..########....",
  ".############.",
  "##############",
];

function hex(c: string) {
  const n = parseInt(c.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function draw(canvas: HTMLCanvasElement) {
  const w = Math.max(1, Math.ceil(canvas.clientWidth / PX));
  const h = Math.max(1, Math.ceil(canvas.clientHeight / PX));
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const colors = STOPS.map(hex);
  const img = ctx.createImageData(w, h);
  const bands = colors.length - 1;
  for (let y = 0; y < h; y++) {
    const t = (y / Math.max(1, h - 1)) * bands;
    const i = Math.min(bands - 1, Math.floor(t));
    const f = t - i;
    for (let x = 0; x < w; x++) {
      // Solid band for most of each step, dithered only near the seam.
      const threshold = (BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16;
      const mix = f < 0.55 ? 0 : (f - 0.55) / 0.45;
      const c = colors[mix > threshold ? i + 1 : i];
      const o = (y * w + x) * 4;
      img.data[o] = c[0];
      img.data[o + 1] = c[1];
      img.data[o + 2] = c[2];
      img.data[o + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);

  const clouds: [number, number][] = [[0.06, 0.12], [0.78, 0.08], [0.88, 0.4], [0.18, 0.46], [0.6, 0.6]];
  for (const [cx, cy] of clouds) {
    const ox = Math.floor(cx * w);
    const oy = Math.floor(cy * h);
    CLOUD.forEach((row, r) => {
      [...row].forEach((cell, c) => {
        if (cell !== "#") return;
        ctx.fillStyle = r === CLOUD.length - 1 ? "#D6E6FB" : "#FFFFFF";
        ctx.fillRect(ox + c, oy + r, 1, 1);
      });
    });
  }
}

export default function PixelSky({ className = "" }: { className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    draw(canvas);
    const ro = new ResizeObserver(() => draw(canvas));
    ro.observe(canvas);
    return () => ro.disconnect();
  }, []);

  return (
    <canvas
      ref={ref}
      aria-hidden="true"
      className={className}
      style={{ imageRendering: "pixelated" }}
    />
  );
}
