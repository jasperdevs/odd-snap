import { useEffect, useRef, useState } from "react";
import { downloadsOf, type Release } from "../hooks/useReleases";
import { useStarCount } from "../hooks/useStarCount";
import { language, t } from "../i18n";

const whole = (count: number) => Math.round(count).toLocaleString(language);
const megabytes = (count: number) => `${whole(count)} MB`;
const percent = (part: number) => part.toLocaleString(language, { style: "percent" });
const seconds = (count: number) => count.toLocaleString(language, { style: "unit", unit: "second", unitDisplay: "narrow", minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** Counts up to a number the first time it is seen. */
function Count({ to, as = whole }: { to: number; as?: (count: number) => string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [part, setPart] = useState(() => (matchMedia("(prefers-reduced-motion: reduce)").matches ? 1 : 0));

  useEffect(() => {
    let frame = 0;
    const watcher = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      watcher.disconnect();
      const start = performance.now();
      const run = (now: number) => {
        const done = Math.min(1, Math.max(0, now - start) / 1400);
        setPart((before) => Math.max(before, 1 - (1 - done) ** 4));
        if (done < 1) frame = requestAnimationFrame(run);
      };
      frame = requestAnimationFrame(run);
    });
    watcher.observe(ref.current!);
    return () => { watcher.disconnect(); cancelAnimationFrame(frame); };
  }, []);

  // The whole number keeps its room, and is what a screen reader says.
  return (
    <span ref={ref} className={part < 1 ? "count counting" : "count"}>
      <span>{as(to)}</span>
      <span aria-hidden="true">{as(to * part)}</span>
    </span>
  );
}

/** A name for a number, with a question mark that tells more about it. */
function Name({ id, text, more }: { id: string; text: string; more: string }) {
  const lastWord = text.slice(text.lastIndexOf(" ") + 1);
  return (
    <dt>
      {text.slice(0, -lastWord.length)}
      <span className={lastWord.length < 15 ? "together" : undefined}>
        {lastWord}
        <span className="why">
          <button type="button" aria-label={t("about.why")} aria-describedby={id}>?</button>
          <span role="tooltip" id={id}>{more}</span>
        </span>
      </span>
    </dt>
  );
}

/**
 * Downloads and stars are live from GitHub. The size is that of the installer for most PCs, and the time is what
 * OddSnap wrote into its own log for "perf.capture.overlay-shown" in 600 captures in December 2026: half took less. The memory is the private working set after five hours of waiting.
 */
export default function Numbers({ releases }: { releases: Release[] }) {
  const stars = useStarCount();
  return (
    <dl className="numbers">
      <div><dt>{t("nav.downloads")}</dt><dd><Count to={downloadsOf(releases)} /></dd></div>
      <div>
        <Name id="stars-why" text={t("about.stars")} more={t("about.starsWhy")} />
        <dd><Count to={stars} /></dd>
      </div>
      <div>
        <Name id="size-why" text={t("c.size")} more={t("dl.dotnet")} />
        <dd><Count to={19} as={megabytes} /></dd>
      </div>
      <div>
        <Name id="speed-why" text={t("about.speed")} more={t("about.speedWhy")} />
        <dd><Count to={0.1} as={seconds} /></dd>
      </div>
      <div>
        <Name id="memory-why" text={t("about.memory")} more={t("about.idleWhy")} />
        <dd><Count to={35} as={megabytes} /></dd>
      </div>
      <div>
        <Name id="processor-why" text={t("about.processor")} more={t("about.idleWhy")} />
        <dd>{percent(0)}</dd>
      </div>
    </dl>
  );
}
