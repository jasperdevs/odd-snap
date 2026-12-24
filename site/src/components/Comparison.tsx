import type { ReactNode } from "react";
import data from "../data/comparison.json";
import Logo from "./Logo";
import { NoIcon, PartlyIcon, YesIcon } from "./Icons";
import { t, type Key } from "../i18n";

type Mark = "yes" | "partly" | "no";
/** Without a mark it is just a fact. A note is a string to translate, or what is the same everywhere: a size, or names of systems. */
type Same = `${number} MB` | `Windows${string}`;
type Cell = [Mark | null, (Key | Same)?];
const isSame = (note: string): note is Same => !note.startsWith("c.");

const apps = ["OddSnap", "Snipping Tool", "ShareX"];

// Checked in December 2026 against each project's own pages. The build writes it out for search engines too.
const rows = data as unknown as [Key, Cell, Cell, Cell][];

const marks: Record<Mark, ReactNode> = { yes: <YesIcon />, partly: <PartlyIcon />, no: <NoIcon /> };

export default function Comparison() {
  return (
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
                <span className={mark ?? "fact"}>
                  {mark && marks[mark]}
                  <span className="note" dir={note && isSame(note) ? "ltr" : undefined}>
                    {note ? (isSame(note) ? note : t(note)) : mark && t(`c.${mark}`)}
                  </span>
                </span>
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
