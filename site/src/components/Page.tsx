import { useState, type ReactNode } from "react";
import { dawn, dissolve } from "./sky";
import { t } from "../i18n";

const sunrise = dissolve(dawn.map((color) => ({ color, rows: 1 })));

/** The top of every page except home: the title at night, and the sun coming up below it. */
export function PageHeader({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="relative ms-[calc(50%-50vw)] -mt-12 w-screen text-white" data-sky>
      <div className="bg-[#081536]">
        <div className="mx-auto max-w-[1080px] px-6 pb-8 pt-20">
          <h1 className="font-pixel text-[36px] leading-[1.15] [overflow-wrap:anywhere] sm:text-[40px]">{title}</h1>
          {children && <p className="mt-3 max-w-[40rem] text-[16px] leading-relaxed">{children}</p>}
        </div>
      </div>
      <div style={sunrise} aria-hidden="true" />
    </div>
  );
}

export function PageSection({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <section className="border-t-2 border-[#0D0D0D] py-8 first:border-t-0">
      <h2 className="font-pixel text-[22px] leading-tight">{title}</h2>
      <div className="mt-3 space-y-3 text-[16px] leading-relaxed text-[#0D0D0D]/75">{children}</div>
    </section>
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
    <div className="min-w-0">
      <p className="font-pixel text-[17px]">{label}</p>
      <div className="mt-2 flex items-stretch border-2 border-[#0D0D0D] bg-white">
        <code className="min-w-0 flex-1 overflow-x-auto whitespace-nowrap px-3 py-2.5 font-mono text-[14px]">{command}</code>
        <button type="button" onClick={copy} className="font-pixel shrink-0 border-l-2 border-[#0D0D0D] px-4 text-[16px] hover:bg-[#0D0D0D] hover:text-white" aria-live="polite">
          {copied ? t("dl.copied") : t("dl.copy")}
        </button>
      </div>
    </div>
  );
}
