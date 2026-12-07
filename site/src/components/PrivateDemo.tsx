import { useEffect, useRef, useState, type CSSProperties } from "react";

const base = import.meta.env.BASE_URL + "assets/site/";
const words = ["jane doe", "*@example.com", "555-0134", "maple street", "sk-*"];

// Each step and how long it lasts (ms).
const steps = [
  { name: "type", ms: 2400 },
  { name: "aim", ms: 700 },
  { name: "drag", ms: 1300 },
  { name: "snap", ms: 450 },
  { name: "result", ms: 4500 },
] as const;
const RESULT = steps.length - 1;

/**
 * Takes a screenshot of a page in a loop; the result is the app's own output for these words.
 * Only plays while visible, can be paused, and is a still picture when motion is turned off.
 * The README shows the same thing as assets/readme-private-info.gif.
 */
export default function PrivateDemo({ label }: { label: string }) {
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
    <div
      ref={root}
      data-step={steps[paused ? RESULT : step].name}
      className="demo-stage"
      style={{ backgroundImage: `url(${base}hero-scene-hills.png)` }}
    >
      <div role="img" aria-label={label}>
        <p className="demo-words">
          <span className="text-[#0D0D0D]/60">words to hide: </span>
          {words.map((word, i) => (
            <span key={word} className="demo-word" style={{ "--i": i } as CSSProperties}>
              {word}{i < words.length - 1 && ", "}
            </span>
          ))}
        </p>
        <div className="demo-screen">
          <img src={base + "private-before.webp"} alt="" width={1200} height={900} />
          <span className="demo-selection" />
          <span className="demo-flash" />
          <svg className="demo-cursor" viewBox="0 0 20 30">
            <path d="M1 1v22l5.500-5.200 3.700 8.700 3.600-1.500-3.600-8.400h7.300z" fill="#fff" stroke="#0D0D0D" strokeWidth="1.500" />
          </svg>
        </div>
        <div className="demo-result">
          <img src={base + "private-after.webp"} alt="" width={1200} height={900} />
        </div>
      </div>
      <button type="button" className="demo-pause" onClick={() => { setPaused((p) => !p); setStep(0); }}>
        {paused ? "play" : "pause"}
      </button>
    </div>
  );
}
