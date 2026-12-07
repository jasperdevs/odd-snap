import { useEffect, useRef } from "react";

// Everything in the sky that moves, in pixels of the sky: 400 by 188 of them.
const WIDTH = 400;
const HEIGHT = 188;

/** Where each star is, and how bright. */
const stars = [[22, 0, 1.0], [27, 0, 0.48], [37, 0, 0.69], [182, 1, 0.87], [337, 1, 0.8], [386, 1, 0.65], [117, 2, 0.88], [377, 2, 0.6], [101, 3, 0.84], [221, 3, 0.87], [121, 4, 0.77], [133, 4, 0.82], [149, 5, 0.63], [160, 5, 0.81], [221, 5, 0.56], [232, 5, 0.46], [290, 5, 0.7], [192, 6, 0.63], [293, 6, 0.69], [41, 7, 0.88], [331, 7, 0.46], [12, 8, 0.92], [131, 8, 0.74], [395, 9, 0.65], [96, 10, 0.64], [187, 10, 0.61], [73, 11, 0.55], [220, 11, 0.83], [305, 11, 0.57], [75, 12, 0.67], [102, 13, 0.89], [143, 13, 0.73], [65, 14, 0.94], [56, 15, 0.46], [200, 15, 0.79], [228, 15, 0.59], [321, 15, 0.81], [352, 15, 0.64], [370, 15, 0.95], [376, 16, 0.59], [156, 17, 0.81], [242, 17, 0.51], [53, 18, 0.53], [104, 18, 0.72], [16, 19, 0.6], [243, 19, 0.93], [292, 19, 0.56], [11, 20, 0.9], [261, 21, 0.73], [371, 21, 0.93], [191, 22, 0.94], [356, 22, 0.5], [78, 23, 0.66], [275, 23, 0.94], [383, 23, 0.95], [122, 24, 0.57], [194, 24, 0.66], [14, 25, 0.67], [334, 25, 0.88], [27, 26, 0.99], [269, 26, 0.87], [392, 26, 0.56], [50, 27, 0.87], [184, 27, 0.76], [272, 28, 0.83], [166, 30, 0.77], [214, 31, 0.86], [286, 31, 0.5], [282, 33, 0.65], [144, 34, 0.89], [232, 34, 0.68], [305, 34, 0.79], [203, 35, 0.48], [127, 36, 0.75], [187, 36, 0.97], [355, 36, 0.96], [35, 37, 0.71], [111, 37, 0.53]];
/** The same for the ones that are a small cross. */
const crosses = [[339, 5, 0.85], [283, 10, 0.86], [90, 15, 0.6], [296, 16, 0.82], [374, 20, 0.98], [152, 23, 0.91], [249, 23, 0.6], [9, 25, 1.0], [107, 30, 0.52], [113, 32, 0.86], [323, 3, 0.99], [278, 31, 0.93]];

/** The higher ones are further away, so they are darker and slower. Speeds are pixels a second. */
const clouds = [
  { top: "#9e9e9e", bottom: "#858f9c", speed: 1.5, at: [[126, 10], [276, 14], [12, 28], [360, 40], [94, 42], [258, 50]], art: ["....wwww......", "..wwwwwwww....", ".wwwwwwwwwwww.", "ssssssssssssss"] },
  { top: "#ffffff", bottom: "#d6e6fb", speed: 2, at: [[340, 82], [176, 90], [276, 98], [124, 106], [40, 112]], art: ["..wwww....", ".wwwwwww..", "ssssssssss"] },
  { top: "#ffffff", bottom: "#d6e6fb", speed: 3, at: [[230, 74], [94, 78], [16, 86], [364, 108], [260, 116]], art: ["....wwwwww........", "..wwwwwwwwww......", ".wwwwwwwwwwwwwww..", "ssssssssssssssssss"] },
];

function draw(g: CanvasRenderingContext2D, seconds: number) {
  g.clearRect(0, 0, WIDTH, HEIGHT);
  g.fillStyle = "#ffffff";
  const twinkle = (i: number, spread: number) => {
    // Every star has its own pace. It dims, goes out for a moment, and comes back.
    const pace = 3.5 + ((i * 37) % 11) * 0.6;
    const at = (seconds / pace + ((i * 61 + spread) % 100) / 100) % 1;
    return at < 0.76 ? 2 : at < 0.83 || at >= 0.93 ? 1 : 0;
  };
  stars.forEach(([x, y, light], i) => {
    g.globalAlpha = (light * twinkle(i, 0)) / 2;
    g.fillRect(x, y, 1, 1);
  });
  crosses.forEach(([x, y, light], i) => {
    const state = twinkle(i, 33);
    g.globalAlpha = (light * state) / 2;
    g.fillRect(x - 1, y, 3, 1);
    g.fillRect(x, y - 1, 1, 3);
    g.globalAlpha = state ? 1 : 0.8; // the middle stays
    g.fillRect(x, y, 1, 1);
  });

  g.globalAlpha = 1;
  for (const { top, bottom, speed, at, art } of clouds) {
    const width = art[0].length;
    for (const [x, y] of at) {
      const left = ((x + width + Math.floor(seconds * speed)) % (WIDTH + width)) - width;
      art.forEach((row, j) => {
        for (const run of row.matchAll(/([^.])*/g)) {
          g.fillStyle = run[1] === "w" ? top : bottom;
          g.fillRect(left + run.index, y + j, run[0].length, 1);
        }
      });
    }
  }
}

/** Clouds that drift and stars that twinkle, always by whole pixels. They hold still when motion is turned off. */
export default function HeroSky() {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const el = canvas.current;
    const g = el?.getContext("2d");
    if (!el || !g) return;
    draw(g, 0);
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;

    let visible = true;
    const observer = new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; });
    observer.observe(el);
    const start = performance.now();
    const timer = setInterval(() => {
      if (visible && !document.hidden) draw(g, (performance.now() - start) / 1000);
    }, 120);
    return () => {
      clearInterval(timer);
      observer.disconnect();
    };
  }, []);

  return <canvas ref={canvas} width={WIDTH} height={HEIGHT} className="absolute inset-0 h-full w-full [image-rendering:pixelated]" aria-hidden="true" />;
}
