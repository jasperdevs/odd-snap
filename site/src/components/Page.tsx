import { useState, type ReactNode } from "react";
import { t } from "../i18n";

export function PageHeader({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <header className="page-header">
      <h1>{title}</h1>
      {children && <p>{children}</p>}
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
