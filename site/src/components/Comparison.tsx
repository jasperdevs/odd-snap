type Mark = "yes" | "partly" | "no";
type Cell = [Mark, string?];

const apps = ["oddsnap", "snipping tool", "sharex"];

// checked december 2026 against each project's own pages
const rows: [string, Cell, Cell, Cell][] = [
  ["hides the words you choose", ["yes", "by itself"], ["partly", "emails and phone numbers, with a click"], ["partly", "by hand, in the editor"]],
  ["finds screenshots by their text", ["yes", "even with typos"], ["no"], ["partly", "by file name, window, or app"]],
  ["scrolling capture", ["yes"], ["no"], ["yes"]],
  ["copies text from the screen", ["yes"], ["yes"], ["yes"]],
  ["records video and gifs", ["yes"], ["partly", "gifs are short, on newer versions"], ["yes"]],
  ["removes backgrounds", ["yes"], ["no"], ["yes"]],
  ["uploads for you", ["yes", "21 services"], ["partly", "through the share menu"], ["yes", "many services"]],
  ["open source", ["yes"], ["no"], ["yes"]],
];

const marks: Record<Mark, { color: string; path: string }> = {
  yes: { color: "#2E8B2E", path: "M10 1h2v3h-2zM8 3h2v3H8zM6 5h2v3H6zM4 7h2v3H4zM2 6h2v3H2zM0 4h2v3H0z" },
  partly: { color: "#B26A00", path: "M1 4h10v3H1z" },
  no: { color: "#8A8A8A", path: "M1 1h2v2H1zM3 3h2v2H3zM5 5h2v2H5zM7 7h2v2H7zM9 9h2v2H9zM9 1h2v2H9zM7 3h2v2H7zM3 7h2v2H3zM1 9h2v2H1z" },
};

export default function Comparison() {
  return (
    <div className="pixel-card mt-6 bg-white">
      <table className="w-full table-fixed border-collapse text-[14px] leading-snug sm:text-[16px]">
        <thead>
          <tr className="border-b-2 border-[#0D0D0D]">
            <td className="w-[36%] sm:w-[31%]" />
            {apps.map((name, i) => (
              <th key={name} scope="col" className={`font-pixel px-0.5 py-3 text-center text-[14px] font-normal sm:px-4 sm:text-[19px] ${i ? "" : "bg-[#0D0D0D] text-white"}`}>
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(([feature, ...cells]) => (
            <tr key={feature} className="border-b border-[#0D0D0D]/15 last:border-b-0">
              <th scope="row" className="px-3 py-3 text-left font-normal sm:px-5">{feature}</th>
              {cells.map(([mark, note], i) => (
                <td key={apps[i]} className={`px-1 py-3 text-center sm:px-4 ${i ? "" : "bg-[#E9F5E4]"}`}>
                  <svg viewBox="0 0 12 12" width="24" height="24" fill={marks[mark].color} shapeRendering="crispEdges" className="mx-auto block" role="img" aria-label={mark}>
                    <path d={marks[mark].path} />
                  </svg>
                  {note && <span className="mt-1 block text-[14px] text-[#0D0D0D]/70 max-sm:sr-only">{note}</span>}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
