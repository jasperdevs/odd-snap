import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { allFeatures, featureGroups } from "../data/features";

const base = import.meta.env.BASE_URL + "assets/site/";

function Arrow({ flip }: { flip?: boolean }) {
  return (
    <svg viewBox="0 0 12 12" width="16" height="16" fill="currentColor" aria-hidden="true" shapeRendering="crispEdges" className={flip ? "-scale-x-100" : ""}>
      <path d="M4 1h2v2H4zM6 3h2v2H6zM8 5h2v2H8zM6 7h2v2H6zM4 9h2v2H4z" />
    </svg>
  );
}

/** Every feature in one slideshow: swipe, use the arrows, or pick one from the list. */
export default function FeatureSlides() {
  const track = useRef<HTMLDivElement>(null);
  const [current, setCurrent] = useState(0);
  const feature = allFeatures[current];
  const group = featureGroups.find((item) => item.features.includes(feature))!;

  // The slide in view is the current one, however it got there.
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) setCurrent(Number((entry.target as HTMLElement).dataset.index));
        }
      },
      { root: el, threshold: 0.6 }
    );
    for (const child of el.children) observer.observe(child);
    return () => observer.disconnect();
  }, []);

  const show = (index: number) => {
    const el = track.current;
    if (!el) return;
    const next = (index + allFeatures.length) % allFeatures.length;
    // Sliding past a dozen pictures is dizzying, so only neighbors slide.
    const near = Math.abs(next - current) === 1 && !matchMedia("(prefers-reduced-motion: reduce)").matches;
    el.scrollTo({ left: next * el.clientWidth, behavior: near ? "smooth" : "instant" });
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    show(current + (e.key === "ArrowRight" ? 1 : -1));
  };

  return (
    <div role="group" aria-label="features" aria-roledescription="slideshow" onKeyDown={onKeyDown}>
      <div className="mt-5 grid grid-cols-2 gap-2 sm:flex sm:gap-3">
        {featureGroups.map((item) => (
          <button
            key={item.name}
            type="button"
            onClick={() => show(allFeatures.indexOf(item.features[0]))}
            aria-pressed={item === group}
            className="font-pixel h-10 border-2 border-[#0D0D0D] bg-white px-2 text-[17px] sm:px-4 hover:bg-[#E8E8E8] aria-pressed:bg-[#0D0D0D] aria-pressed:text-white"
          >
            {item.name}
          </button>
        ))}
      </div>

      <div className="mt-5 grid gap-x-8 gap-y-5 md:grid-cols-[minmax(0,1fr)_16rem]">
        <div className="pixel-card self-start bg-[#1d55c9]">
          <div ref={track} className="no-scrollbar flex snap-x snap-mandatory overflow-x-auto" tabIndex={0} role="region" aria-label="feature pictures">
            {allFeatures.map((item, i) => (
              <img
                key={item.img}
                data-index={i}
                src={`${base}${item.img}.webp`}
                alt={item.alt}
                width={1800}
                height={1200}
                loading={Math.abs(i - current) <= 1 ? "eager" : "lazy"}
                decoding="async"
                className="aspect-[3/2] h-auto w-full shrink-0 snap-center object-cover"
              />
            ))}
          </div>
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

        <div className="relative min-h-[8.5rem] sm:min-h-[5rem]">
          <div aria-live="polite">
            <h3 className="font-pixel pr-28 text-[20px] leading-10">{feature.title}</h3>
            <p className="mt-1 text-[16px] leading-relaxed text-[#0D0D0D]/75 sm:pr-32">{feature.desc}</p>
          </div>
          <div className="absolute right-0 top-0 flex gap-3">
            <button type="button" className="pixel-btn pixel-btn-sm pixel-btn-icon bg-white" onClick={() => show(current - 1)} aria-label="previous feature">
              <Arrow flip />
            </button>
            <button type="button" className="pixel-btn pixel-btn-sm pixel-btn-icon bg-white" onClick={() => show(current + 1)} aria-label="next feature">
              <Arrow />
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
