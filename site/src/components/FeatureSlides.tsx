import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import PrivateDemo, { PRIVATE_DEMO_MS } from "./PrivateDemo";
import { allFeatures, featureGroups } from "../data/features";

const base = import.meta.env.BASE_URL + "assets/site/";

function Arrow({ flip }: { flip?: boolean }) {
  return (
    <svg viewBox="0 0 12 12" width="16" height="16" fill="currentColor" aria-hidden="true" shapeRendering="crispEdges" className={flip ? "-scale-x-100" : ""}>
      <path d="M4 1h2v2H4zM6 3h2v2H6zM8 5h2v2H8zM6 7h2v2H6zM4 9h2v2H4z" />
    </svg>
  );
}

// Not clientWidth, which is rounded: over 30 slides that adds up to a visible gap.
const slideWidth = (track: HTMLElement) => track.getBoundingClientRect().width;

const STILL_MS = 5000;
const SHORTEST_MS = 5000;

/** Long enough to look at a picture, or to see an animation to its end. Very short ones play twice. */
function timeFor(feature: (typeof allFeatures)[number]) {
  if (feature.demo) return PRIVATE_DEMO_MS;
  if (!feature.ms) return STILL_MS;
  return feature.ms * Math.ceil(SHORTEST_MS / feature.ms);
}

/**
 * Every feature in one slideshow. It goes through one group after the other by itself, and waits while someone points at
 * it, uses it, or cannot see it. Or swipe, use the arrows, or pick one from the list.
 */
export default function FeatureSlides() {
  const track = useRef<HTMLDivElement>(null);
  const settle = useRef(0);
  const [current, setCurrent] = useState(0);
  const [paused, setPaused] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const shown = useRef(0);
  const feature = allFeatures[current];
  const group = featureGroups.find((item) => item.features.includes(feature))!;

  const select = (index: number) => {
    shown.current = index;
    setCurrent(index);
  };

  const show = (index: number) => {
    const el = track.current;
    if (!el) return;
    const next = (index + allFeatures.length) % allFeatures.length;
    // Sliding past a dozen pictures is dizzying, so only neighbors slide.
    const near = Math.abs(next - shown.current) === 1 && !matchMedia("(prefers-reduced-motion: reduce)").matches;
    select(next);
    el.scrollTo({ left: next * slideWidth(el), behavior: near ? "smooth" : "instant" });
  };

  // Once scrolling stops, the text always belongs to the picture that is on screen.
  const onScroll = () => {
    clearTimeout(settle.current);
    settle.current = window.setTimeout(() => {
      const el = track.current;
      if (el) select(Math.min(allFeatures.length - 1, Math.round(el.scrollLeft / slideWidth(el))));
    }, 120);
  };

  // Slides change width with the window, so line the current one up again.
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const observer = new ResizeObserver(() => el.scrollTo({ left: shown.current * slideWidth(el), behavior: "instant" }));
    observer.observe(el);
    return () => {
      observer.disconnect();
      clearTimeout(settle.current);
    };
  }, []);

  useEffect(() => {
    if (!root.current) return;
    const observer = new IntersectionObserver(([entry]) => setVisible(entry.isIntersecting), { threshold: 0.4 });
    observer.observe(root.current);
    return () => observer.disconnect();
  }, []);

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    show(shown.current + (e.key === "ArrowRight" ? 1 : -1));
  };

  return (
    <div
      ref={root}
      role="group"
      aria-label="features"
      aria-roledescription="slideshow"
      onKeyDown={onKeyDown}
      onPointerEnter={(e) => setBusy(e.pointerType === "mouse")}
      onPointerLeave={() => setBusy(false)}
      onFocus={(e) => e.target.matches(":focus-visible") && setBusy(true)}
      onBlur={() => setBusy(false)}
    >
      <div className="mt-5 grid grid-cols-2 gap-2 sm:flex sm:gap-3">
        {featureGroups.map((item) => (
          <button
            key={item.name}
            type="button"
            onClick={() => show(allFeatures.indexOf(item.features[0]))}
            aria-pressed={item === group}
            className="font-pixel h-10 border-2 max-sm:last:odd:col-span-2 border-[#0D0D0D] bg-white px-2 text-[17px] sm:px-4 hover:bg-[#E8E8E8] aria-pressed:bg-[#0D0D0D] aria-pressed:text-white"
          >
            {item.name}
          </button>
        ))}
      </div>

      <div className="mt-5 grid gap-x-8 gap-y-5 md:grid-cols-[minmax(0,1fr)_16rem]">
        <div className="pixel-card relative self-start bg-[#1d55c9]">
          <div ref={track} onScroll={onScroll} className="no-scrollbar flex snap-x snap-mandatory overflow-x-auto" tabIndex={0} role="region" aria-label="feature pictures">
            {allFeatures.map((item, i) => (
              <div key={item.title} data-index={i} className="relative aspect-[3/2] w-full shrink-0 snap-center">
                {item.demo ? (
                  <PrivateDemo label={item.alt} paused={paused} />
                ) : (
                  // Only the slide on screen moves, so every animation starts at its beginning.
                  <img
                    src={`${base}${item.still && (i !== current || paused) ? item.still : item.img}.webp`}
                    alt={item.alt}
                    width={1800}
                    height={1200}
                    loading={Math.abs(i - current) <= 1 ? "eager" : "lazy"}
                    decoding="async"
                    className="h-full w-full object-cover"
                  />
                )}
              </div>
            ))}
          </div>
          <button type="button" className="demo-pause" onClick={() => setPaused(!paused)}>
            {paused ? "play" : "pause"}
          </button>
          {/* The bar is also the clock: when it is full, the next one comes. */}
          {!paused && (
            <span
              key={current}
              className="slide-clock"
              style={{ animationDuration: `${timeFor(feature)}ms`, animationPlayState: visible && !busy ? "running" : "paused" }}
              onAnimationEnd={() => show(shown.current + 1)}
              aria-hidden="true"
            />
          )}
        </div>

        <ul className="hidden md:block">
          {group.features.map((item) => (
            <li key={item.title}>
              <button
                type="button"
                onClick={() => show(allFeatures.indexOf(item))}
                aria-current={item === feature}
                className="w-full border-l-4 border-[#0D0D0D]/15 px-4 py-2.5 text-left text-[16px] leading-snug hover:border-[#0D0D0D]/50 aria-[current=true]:border-[#0D0D0D] aria-[current=true]:bg-[#0D0D0D]/6"
              >
                {item.title}
              </button>
            </li>
          ))}
        </ul>

        <div className="relative min-h-[8.5rem] sm:min-h-[6.5rem]">
          <div aria-live={paused || busy ? "polite" : "off"}>
            <h3 className="font-pixel pr-28 text-[20px] leading-10">{feature.title}</h3>
            <p className="text-[14px] text-[#0D0D0D]/70 md:hidden">{group.features.indexOf(feature) + 1} of {group.features.length} in {group.name}</p>
            <p className="mt-1 text-[16px] leading-relaxed text-[#0D0D0D]/75 sm:pr-32">{feature.desc}</p>
          </div>
          <div className="absolute right-0 top-0 flex gap-3">
            <button type="button" className="pixel-btn pixel-btn-sm pixel-btn-icon bg-white" onClick={() => show(shown.current - 1)} aria-label="previous feature">
              <Arrow flip />
            </button>
            <button type="button" className="pixel-btn pixel-btn-sm pixel-btn-icon bg-white" onClick={() => show(shown.current + 1)} aria-label="next feature">
              <Arrow />
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
