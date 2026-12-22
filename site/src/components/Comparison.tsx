import type { ReactNode } from "react";
import { NoIcon, PartlyIcon, YesIcon } from "./Icons";
import { t, type Key } from "../i18n";

type Mark = "yes" | "partly" | "no";
/** Without a mark it is just a fact, like a size. A note is a string to translate, or a size, which is the same everywhere. */
type Cell = [Mark | null, (Key | `${number} MB`)?];
const isSize = (note: string): note is `${number} MB` => note.endsWith(" MB");

const apps = ["OddSnap", "Snipping Tool", "ShareX"];

// Checked in December 2026 against each project's own pages
const rows: [Key, Cell, Cell, Cell][] = [
  ["c.size", [null, "93 MB"], [null, "c.withWindows"], [null, "168 MB"]],
  ["c.scrolling", ["yes"], ["no"], ["yes"]],
  ["c.design", ["yes"], ["yes"], ["partly", "c.ownLook"]],
  ["c.records", ["yes"], ["partly", "c.trims"], ["partly", "c.trims"]],
  ["c.copies", ["yes"], ["yes"], ["yes"]],
  ["c.blacks", ["yes", "c.byItself"], ["partly", "c.emails"], ["partly", "c.byHand"]],
  ["c.finds", ["yes", "c.typos"], ["no"], ["partly", "c.byName"]],
  ["c.captions", ["yes", "c.onPc"], ["partly", "c.clipchamp"], ["no"]],
  ["c.pins", ["yes"], ["no"], ["yes"]],
  ["c.removes", ["yes"], ["no"], ["yes"]],
  ["c.picker", ["yes"], ["partly", "c.copilot"], ["yes"]],
  ["c.qr", ["yes"], ["partly", "c.onlyQr"], ["yes"]],
  ["c.uploads", ["yes", "c.21"], ["partly", "c.share"], ["yes", "c.many"]],
  ["c.names", ["yes"], ["no"], ["yes"]],
  ["c.portable", ["yes"], ["no"], ["yes"]],
  ["c.open", ["yes"], ["no"], ["yes"]],
];

const marks: Record<Mark, ReactNode> = { yes: <YesIcon />, partly: <PartlyIcon />, no: <NoIcon /> };

export default function Comparison() {
  return (
    <table className="comparison">
      <thead>
        <tr>
          <td />
          {apps.map((name) => <th key={name} scope="col">{name}</th>)}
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
                  <span className="note" dir={note && isSize(note) ? "ltr" : undefined}>
                    {note ? (isSize(note) ? note : t(note)) : mark && t(`c.${mark}`)}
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
