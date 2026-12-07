import { Odd } from "./HeroLogo";
import { dissolve } from "./sky";

type Mark = "yes" | "partly" | "no";
/** Without a mark it is just a fact, like a size. */
type Cell = [Mark | null, string?];

const apps = ["oddsnap", "snipping tool", "sharex"];

// checked december 2026 against each project's own pages
const rows: [string, Cell, Cell, Cell][] = [
  ["download size", [null, "89 mb"], [null, "comes with windows"], [null, "168 mb"]],
  ["scrolling capture", ["yes"], ["no"], ["yes"]],
  ["modern windows 11 design", ["yes"], ["yes"], ["partly", "its own look"]],
  ["records video and gifs, with an editor", ["yes"], ["partly", "trims only"], ["partly", "trims only"]],
  ["copies text from the screen", ["yes"], ["yes"], ["yes"]],
  ["blacks out the words you choose", ["yes", "by itself"], ["partly", "emails and numbers"], ["partly", "by hand"]],
  ["finds screenshots by their text", ["yes", "even with typos"], ["no"], ["partly", "by name or app"]],
  ["captions for recordings", ["yes", "made on your pc"], ["partly", "in clipchamp"], ["no"]],
  ["pins screenshots on top", ["yes"], ["no"], ["yes"]],
  ["removes backgrounds", ["yes"], ["no"], ["yes"]],
  ["color picker", ["yes"], ["partly", "on copilot+ pcs"], ["yes"]],
  ["reads qr codes and barcodes", ["yes"], ["partly", "only qr codes"], ["yes"]],
  ["uploads for you", ["yes", "21 services"], ["partly", "in the share menu"], ["yes", "many services"]],
  ["your own file names", ["yes"], ["no"], ["yes"]],
  ["portable version", ["yes"], ["no"], ["yes"]],
  ["open source", ["yes"], ["no"], ["yes"]],
];

const marks: Record<Mark, { color: string; path: string }> = {
  yes: { color: "#1F8A3B", path: "M10 1h2v3h-2zM8 3h2v3H8zM6 5h2v3H6zM4 7h2v3H4zM2 6h2v3H2zM0 4h2v3H0z" },
  partly: { color: "#C27A00", path: "M1 5h10v2H1z" },
  no: { color: "#A3A9B5", path: "M1 1h2v2H1zM3 3h2v2H3zM5 5h2v2H5zM7 7h2v2H7zM9 9h2v2H9zM9 1h2v2H9zM7 3h2v2H7zM3 7h2v2H3zM1 9h2v2H1z" },
};

// Our column is a piece of the sky: night at the top, and morning for the rest.
const MORNING = "#e6effe";
const { height: skyHeight, ...sky } = dissolve([{ color: "#081536", rows: 10 }, { color: "#3f82e8", rows: 1 }, { color: MORNING, rows: 1 }], true);

export default function Comparison() {
  return (
    <div className="relative mt-16">
      {/* Standing on top of its own column. */}
      <span className="absolute bottom-full left-[47%] -translate-x-1/2 sm:left-[42%]">
        <Odd dark size={64} />
      </span>
      <div className="pixel-card bg-white">
        <table className="w-full table-fixed border-collapse text-[14px] leading-snug sm:text-[16px]">
          <thead>
            <tr className="align-top">
              <td className="w-[34%] sm:w-[30%]" />
              {apps.map((name, i) => (
                <th
                  key={name}
                  scope="col"
                  className={`font-pixel px-0.5 pt-2.5 text-center text-[14px] font-normal leading-tight sm:pl-7 sm:pr-3 sm:text-left sm:text-[20px] ${i ? "" : "text-white"}`}
                  style={i ? undefined : { ...sky, backgroundColor: MORNING, height: skyHeight }}
                >
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map(([feature, ...cells]) => (
              <tr key={feature} className="h-[52px] border-t border-[#081536]/12">
                <th scope="row" className="px-3 py-2 text-left font-normal sm:px-6">{feature}</th>
                {cells.map(([mark, note], i) => (
                  <td key={apps[i]} className="px-1 py-2 sm:pl-7 sm:pr-3" style={i ? undefined : { backgroundColor: MORNING }}>
                    <span className="flex items-center justify-center gap-3 sm:justify-start">
                      {mark && (
                        <svg viewBox="0 0 12 12" width="24" height="24" fill={marks[mark].color} shapeRendering="crispEdges" className="shrink-0" aria-hidden="true">
                          <path d={marks[mark].path} />
                        </svg>
                      )}
                      <span className={`${mark ? "text-[15px] max-sm:sr-only" : "text-center text-[13px] sm:text-left sm:text-[17px]"} ${!mark && i === 2 ? "text-[#D12C22]" : mark === "no" ? "text-[#0D0D0D]/55" : i ? "text-[#0D0D0D]/75" : "text-[#081536]"}`}>{note ?? mark}</span>
                    </span>
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
