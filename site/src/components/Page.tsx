import { useState, type ReactNode } from "react";
import { Backdrop, HeaderPicture, type HeaderPattern } from "./Patterns";
import { t } from "../i18n";

const backdrops = { downloads: "low", donate: "left", privacy: "peek", missing: "roll" } as const;

export function PageHeader({ title, pattern, action, children }: { title: string; pattern: HeaderPattern; action?: ReactNode; children: ReactNode }) {
  return (
    <header className="page-header">
      <Backdrop of={backdrops[pattern]} />
      <div>
        <h1>{title}</h1>
        <p>{children}</p>
        {action}
      </div>
      <HeaderPicture of={pattern} />
    </header>
  );
}

/** A command to run, with a button that copies it. */
export function CopyCommand({ label, command }: { label: string; command: string }) {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false); // the command is selectable text, so it can still be copied by hand
    }
  };

  return (
    <div className="command">
      <p>{label}</p>
      <div>
        <code dir="ltr">{command}</code>
        <button type="button" onClick={copy} aria-live="polite">{copied ? t("dl.copied") : t("dl.copy")}</button>
      </div>
    </div>
  );
}
