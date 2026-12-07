/** One letter for each pixel. A dot is empty, and "x" takes the color of the text. */
export function Pixels({ rows, colors, size }: { rows: string[]; colors?: Record<string, string>; size: number | string }) {
  const width = rows[0].length;
  const paths: Record<string, string> = {};
  rows.forEach((row, y) => {
    for (const run of row.matchAll(/([^.])\1*/g)) {
      paths[run[1]] = (paths[run[1]] ?? "") + `M${run.index} ${y}h${run[0].length}v1h-${run[0].length}z`;
    }
  });

  return (
    <svg
      viewBox={`0 0 ${width} ${rows.length}`}
      style={{ width: size }}
      shapeRendering="crispEdges"
      className="block h-auto shrink-0"
      aria-hidden="true"
    >
      {Object.entries(paths).map(([letter, d]) => (
        <path key={letter} d={d} fill={colors?.[letter] ?? "currentColor"} />
      ))}
    </svg>
  );
}

const github = [
  ".....xxxxxx.....",
  "...xxxxxxxxxx...",
  "..xxxxxxxxxxxx..",
  ".xx..xxxxxx..xx.",
  ".xx...xxxx...xx.",
  "xxx..........xxx",
  "xx............xx",
  "xx............xx",
  "xx............xx",
  "xx............xx",
  "xxx..........xxx",
  ".xxxx......xxxx.",
  ".x.xxx....xxxxx.",
  "..x.......xxxx..",
  "...xxx....xxx...",
  ".....x....x.....",
];

const windows = [
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "................",
  "................",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
  "xxxxxxx..xxxxxxx",
];

const paypal = [
  "................",
  "...nnnnnnnn.....",
  "...nnnnnnnnnn...",
  "...nnnnnnnnnnn..",
  "..nnnnnnnnnnnnb.",
  "..nnnnnnnnnnnnbb",
  "..nnnnnnnnnnnnbb",
  "..nnnnnnnnnnnbbb",
  ".nnnnnnnnnnnbbbb",
  ".nnnnnnnnnbbbbb.",
  ".nnnnbbbbbbbbbb.",
  ".nnnnbbbbbbbb...",
  ".nnnbbbbb.......",
  ".nnnbbbb........",
  "....bbbb........",
  "....bbb.........",
];

const kofi = [
  "................",
  "................",
  "xxxxxxxxxxxx....",
  "xwwwwwwwwwwxxxx.",
  "xwwrrwwrrwwx..xx",
  "xwrrrrrrrrwx...x",
  "xwrrrrrrrrwx...x",
  "xwrrrrrrrrwx..xx",
  "xwwrrrrrrwwxxxx.",
  "xwwwrrrrwwwx....",
  "xwwwwrrwwwwx....",
  "xxwwwwwwwwxx....",
  ".xxxxxxxxxx.....",
  "................",
];

export const GitHubIcon = ({ size = 16 }: { size?: number }) => <Pixels rows={github} size={size} />;
export const WindowsIcon = ({ size = 16 }: { size?: number }) => <Pixels rows={windows} size={size} />;
export const PayPalIcon = ({ size = 48 }: { size?: number }) => <Pixels rows={paypal} colors={{ n: "#003087", b: "#0093e0" }} size={size} />;
export const KofiIcon = ({ size = 48 }: { size?: number }) => <Pixels rows={kofi} colors={{ w: "#ffffff", r: "#ff5a3c" }} size={size} />;
