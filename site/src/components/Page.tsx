import { useState, type ReactNode } from "react";

const scene = `url(${import.meta.env.BASE_URL}assets/site/hero-sky.png)`;

/** The top of every page except home: a strip of the home page's sky with the title on it. */
export function PageHeader({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div
      className="relative left-1/2 w-screen -translate-x-1/2 border-b-2 border-[#0D0D0D] bg-[#1d55c9] text-white [image-rendering:pixelated]"
      style={{ backgroundImage: scene, backgroundSize: "3200px auto", backgroundPosition: "50% -440px" }}
    >
      <div className="mx-auto max-w-[1080px] px-6 py-10">
        <h1 className="font-pixel text-[36px] leading-none [text-shadow:3px_3px_0_#081536] sm:text-[40px]">{title}</h1>
        {children && <p className="mt-3 max-w-[40rem] text-[16px] leading-relaxed [text-shadow:1px_1px_0_#081536]">{children}</p>}
      </div>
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
          {copied ? "copied" : "copy"}
        </button>
      </div>
    </div>
  );
}
