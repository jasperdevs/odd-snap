import { useLayoutEffect, useRef, type ReactNode } from "react";
import { usePlayback } from "./Playback";
import { toolIcons } from "./Icons";
import HowTo from "./HowTo";
import { HeroBursts } from "./Patterns";
import Logo from "./Logo";
import Toast from "./Toast";
import { useTrySnap } from "./useTrySnap";
import { here } from "../data/systems";
import { t } from "../i18n";

// The app fits a preview in 332 by 220, makes it at most twice as big, and leaves room for its buttons.
const TALLEST = 220 / 332, MOST = 2, ROOM = { w: 152, h: 100 };

const tools = ["steps", "private", "scrolling", "ocr", "recording"] as const;

/**
 * A desktop where a screenshot of part of a window is taken, over and over: the part that says how that
 * works. Dragging over it with the mouse takes one of the page itself.
 */
export default function HeroDemo({ children }: { children: ReactNode }) {
  const { playing } = usePlayback();
  const { dragged, taken, clear, handlers } = useTrySnap();
  const scene = useRef<HTMLDivElement>(null);
  const shot = useRef<HTMLDivElement>(null);
  const demo = useRef<HTMLDivElement>(null);

  // The screenshot is a smaller copy of the page, moved so only the chosen area shows.
  useLayoutEffect(() => {
    if (!taken || !scene.current || !shot.current || !demo.current) return;
    const { width, height } = scene.current.getBoundingClientRect();
    const widest = demo.current.offsetWidth;
    const scale = Math.min(widest / taken.w, (widest * TALLEST) / taken.h, MOST);
    const w = taken.w * scale, h = taken.h * scale;
    const copy = scene.current.cloneNode(true) as HTMLElement;
    copy.inert = true;
    Object.assign(copy.style, {
      position: "absolute", left: "0", top: "0", width: `${width}px`, height: `${height}px`,
      transformOrigin: "0 0", transform: `scale(${scale}) translate(${-taken.x}px, ${-taken.y}px)`,
    });
    Object.assign(shot.current.style, {
      position: "relative", overflow: "hidden", width: `${w}px`, height: `${h}px`,
      margin: `${Math.max(0, ROOM.h - h) / 2}px ${Math.max(0, ROOM.w - w) / 2}px`,
    });
    shot.current.replaceChildren(copy);
  }, [taken]);

  return (
    <section className={`desktop ${playing ? "" : "paused"} ${dragged || taken ? "manual" : ""}`} {...handlers}>
      <div ref={scene} className="desktop-scene selected">
        <HeroBursts />
        <div className="desktop-text on-blue">{children}</div>
        <div className="desktop-screen" role="img" aria-label={t("f.select.t")} dir="ltr">
          <div className="desktop-window">
            {here === "Mac" ? (
              <div className="window-title mac">
                <svg viewBox="0 0 52 12"><circle cx="6" cy="6" r="6" fill="#ff5f57" /><circle cx="26" cy="6" r="6" fill="#febc2e" /><circle cx="46" cy="6" r="6" fill="#28c840" /></svg>
                OddSnap
              </div>
            ) : (
              <div className="window-title">
                <Logo />
                OddSnap
                <svg viewBox="0 0 92 12" fill="none" stroke="currentColor"><path d="M1 6h10M41.500 1.500h9v9h-9zM81 1l10 10M91 1 81 11" /></svg>
              </div>
            )}
            <HowTo />
            <ul dir="auto">
              {tools.map((id) => <li key={id}>{toolIcons[id]}{t(`f.${id}.t`)}</li>)}
            </ul>
            <span className="desktop-selection" />
            <svg className="desktop-cursor" viewBox="0 0 14 21" aria-hidden="true">
              <path d="M1 1v16l3.800-3.600 2.500 5.900 2.500-1.100-2.500-5.700h5.200z" fill="#fff" stroke="#000" strokeWidth="1.200" strokeLinejoin="round" />
            </svg>
          </div>
        </div>
      </div>
      {dragged && <span className="try-selection" style={{ left: dragged.x, top: dragged.y, width: dragged.w, height: dragged.h }} />}
      <Toast kind="demo"><div ref={demo}><HowTo /></div></Toast>
      {taken && <Toast key={`${taken.x} ${taken.y} ${taken.w} ${taken.h}`} kind="taken" onGone={clear}><div ref={shot} /></Toast>}
    </section>
  );
}
