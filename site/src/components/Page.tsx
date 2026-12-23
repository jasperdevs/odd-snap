import { useState, type ReactNode } from "react";
import { t } from "../i18n";

export function PageHeader({ title, pattern, children }: { title: string; pattern: string; children?: ReactNode }) {
  return (
    <header className="page-header">
      <div>
        <h1>{title}</h1>
        {children && <p>{children}</p>}
      </div>
      <span style={{ backgroundImage: `url(${import.meta.env.BASE_URL}assets/site/pattern-${pattern}.svg)` }} />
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
