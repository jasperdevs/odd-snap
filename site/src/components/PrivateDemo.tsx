import { useEffect, useRef, useState, type CSSProperties } from "react";

const base = import.meta.env.BASE_URL + "assets/site/";
const words = ["jane doe", "*@example.com", "555-0134", "maple street", "sk-*"];

// Each step and how long it lasts (ms).
const steps = [
  { name: "type", ms: 2600 },
  { name: "aim", ms: 700 },
  { name: "drag", ms: 1300 },
  { name: "snap", ms: 450 },
  { name: "result", ms: 5000 },
] as const;
const RESULT = steps.length - 1;

/**
 * Takes a screenshot of a page in a loop; the result is the app's own output for these words.
 * Only plays while visible, can be paused, and is a still picture when motion is turned off.
 */
export default function PrivateDemo() {
  const root = useRef<HTMLDivElement>(null);
  const [step, setStep] = useState(RESULT);
  const [visible, setVisible] = useState(false);
  const [paused, setPaused] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const playing = visible && !paused;

  useEffect(() => {
    if (!root.current) return;
    const observer = new IntersectionObserver(([entry]) => {
      setVisible(entry.isIntersecting);
      if (entry.isIntersecting) setStep(0);
    }, { threshold: 0.35 });
    observer.observe(root.current);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!playing) return;
    const timer = setTimeout(() => setStep((s) => (s + 1) % steps.length), steps[step].ms);
    return () => clearTimeout(timer);
  }, [playing, step]);

  return (
    <div ref={root} data-step={steps[paused ? RESULT : step].name} className="grid items-center gap-x-12 gap-y-8 md:grid-cols-[2fr_3fr]">
      <div>
        <h2 className="section-title">hides your private info by itself</h2>
        <p className="mt-3 text-[16px] leading-relaxed text-[#0D0D0D]/75">
          type the words you never want to show. oddsnap finds them in every screenshot and blacks them out before it's copied, saved, or uploaded. it all happens on your pc.
        </p>
        <p className="font-pixel mt-6 text-[18px]">words to hide</p>
        <p className="mt-2 border-2 border-[#0D0D0D] bg-white px-3 py-2.5 text-[16px] leading-relaxed">
          {words.map((word, i) => (
            <span key={word} className="demo-word" style={{ "--i": i } as CSSProperties}>
              {word}{i < words.length - 1 && ", "}
            </span>
          ))}
        </p>
        <p className="mt-3 text-[15px] leading-relaxed text-[#0D0D0D]/70">very small text can be missed, so take a quick look before you share.</p>
        <button type="button" className="pixel-btn pixel-btn-sm mt-5 bg-white" onClick={() => { setPaused((p) => !p); setStep(0); }}>
          {paused ? "play demo" : "pause demo"}
        </button>
      </div>

      <div className="demo-stage pixel-card" style={{ backgroundImage: `url(${base}hero-scene-hills.png)` }}>
        <div className="demo-screen">
          <img src={base + "private-before.webp"} alt="An account page with a name, email address, phone number, address and key" width={1200} height={900} />
          <span className="demo-selection" aria-hidden="true" />
          <span className="demo-flash" aria-hidden="true" />
          <svg className="demo-cursor" viewBox="0 0 20 30" aria-hidden="true">
            <path d="M1 1v22l5.500-5.200 3.700 8.700 3.600-1.500-3.600-8.400h7.300z" fill="#fff" stroke="#0D0D0D" strokeWidth="1.500" />
          </svg>
        </div>
        <figure className="demo-result">
          <img src={base + "private-after.webp"} alt="The screenshot of that page, with all of those blacked out" width={1200} height={900} />
          <figcaption className="font-pixel">your screenshot</figcaption>
        </figure>
      </div>
    </div>
  );
}
