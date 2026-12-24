import type { CSSProperties, ReactNode } from "react";
import data from "../data/comparison.json";
import Logo from "./Logo";
import { NoIcon, PartlyIcon, YesIcon } from "./Icons";
import { t, type Key } from "../i18n";

type Mark = "yes" | "partly" | "no";
/** Without a mark it is just a fact. A note is a string to translate, or what is the same everywhere: a price, or a name. */
type Cell = [Mark | null, string?];
const isKey = (note: string): note is Key => /^(c|fact)\./.test(note);

// Checked in December 2026 on each maker's own pages. The build writes it out for search engines too.
const { apps } = data;
const rows = data.rows as unknown as [Key, ...Cell[]][];

/** How much of the largest download this one is, for a bar that shows it. */
const largest = 435;
const partOf = (note?: string) => Number(/^(\d+) MB$/.exec(note ?? "")?.[1] ?? 0) / largest;

const marks: Record<Mark, ReactNode> = { yes: <YesIcon />, partly: <PartlyIcon />, no: <NoIcon /> };

export default function Comparison() {
  return (
    <div className="comparison-place" tabIndex={0} role="group" aria-label={t("home.compare")}>
      <table className="comparison">
        <thead>
          <tr>
            <td />
            {apps.map((name) => <th key={name} scope="col">{name === "OddSnap" && <Logo />}{name}</th>)}
          </tr>
        </thead>
        <tbody>
          {rows.map(([feature, ...cells]) => (
            <tr key={feature}>
              <th scope="row">{t(feature)}</th>
              {cells.map(([mark, note], i) => (
                <td key={apps[i]}>
                  <span className={mark ?? (note === "c.unknown" ? "unknown" : "fact")}>
                    {mark && marks[mark]}
                    <span className="note" dir={note && !isKey(note) ? "ltr" : undefined}>
                      {note ? (isKey(note) ? t(note) : note) : mark && t(`c.${mark}`)}
                    </span>
                    {partOf(note) > 0 && <i className="size" style={{ "--part": partOf(note) } as CSSProperties} />}
                  </span>
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
