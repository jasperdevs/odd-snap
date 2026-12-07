/** The sky of the home page, from night to morning. */
export const dawn = ["#081536", "#0e2460", "#163d9b", "#1d55c9", "#2a69d8", "#3f82e8", "#5c9af0", "#82b3f6", "#a9cbf9", "#cfe2fc", "#eaf0ff"];

/** How one color turns into the next: a few pixels, every other one, then almost all of them. */
const DITHER = ["x...", ".x.x", "x.x.", "xx.x"];
const PIXEL = 4;

/**
 * Bands of color that dissolve into each other pixel by pixel, as a background that repeats sideways.
 * The last color dissolves into whatever is behind it, unless it is solid.
 */
export function dissolve(bands: { color: string; rows: number }[], solid = false) {
  let y = 0;
  let shapes = "";
  bands.forEach(({ color, rows }, i) => {
    const next = bands[i + 1]?.color;
    shapes += `<rect y="${y}" width="4" height="${rows + (next ? DITHER.length : 0)}" fill="${color}"/>`;
    y += rows;
    if (!next && solid) return;
    for (const row of DITHER) {
      [...row].forEach((dot, x) => {
        // Between two colors the dots are the next one. At the end they are what is left of the last.
        if (next ? dot === "x" : dot === ".") shapes += `<rect x="${x}" y="${y}" width="1" height="1" fill="${next ?? color}"/>`;
      });
      y += 1;
    }
  });

  return tile(shapes, y);
}

/** Which pixels go first when there are fewer and fewer of them, spread out evenly. */
const ORDER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/** One color that thins out pixel by pixel until nothing is left. */
export function fade(color: string, rows: number) {
  let shapes = "";
  for (let y = 0; y < rows; y++) {
    const left = 16 * (1 - (y + 1) / (rows + 1));
    ORDER[y % 4].forEach((turn, x) => {
      if (turn < left) shapes += `<rect x="${x}" y="${y}" width="1" height="1" fill="${color}"/>`;
    });
  }
  return tile(shapes, rows);
}

function tile(shapes: string, rows: number) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${4 * PIXEL}" height="${rows * PIXEL}" viewBox="0 0 4 ${rows}" shape-rendering="crispEdges">${shapes}</svg>`;
  return { height: rows * PIXEL, backgroundImage: `url("data:image/svg+xml,${encodeURIComponent(svg)}")`, backgroundRepeat: "repeat-x" };
}
