import { useEffect, useRef, useState } from "react";
import { downloadsOf, type Release } from "../hooks/useReleases";
import { useStarCount } from "../hooks/useStarCount";
import { language, t } from "../i18n";

/** Counts up to a number the first time it is seen. */
function Count({ to }: { to: number }) {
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
      <span>{to.toLocaleString(language)}</span>
      <span aria-hidden="true">{Math.round(to * part).toLocaleString(language)}</span>
    </span>
  );
}

/** Live from GitHub. */
export default function Numbers({ releases }: { releases: Release[] }) {
  const stars = useStarCount();
  return (
    <dl className="numbers">
      <div><dt>{t("nav.downloads")}</dt><dd><Count to={downloadsOf(releases)} /></dd></div>
      <div>
        <dt>
          {t("about.stars")}
          <span className="why">
            <button type="button" aria-label={t("about.why")} aria-describedby="stars-why">?</button>
            <span role="tooltip" id="stars-why">{t("about.starsWhy")}</span>
          </span>
        </dt>
        <dd><Count to={stars} /></dd></div>
    </dl>
  );
}
