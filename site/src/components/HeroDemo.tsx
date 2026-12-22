import { useLayoutEffect, useRef, type ReactNode } from "react";
import { PlaybackButton, usePlayback } from "./Playback";
import Toast from "./Toast";
import { useTrySnap } from "./useTrySnap";
import { t } from "../i18n";

const base = import.meta.env.BASE_URL + "assets/site/";
// The app fits a preview in 332 by 220, makes it at most twice as big, and leaves room for its buttons.
const TALLEST = 220 / 332, MOST = 2, ROOM = { w: 152, h: 100 };

/**
 * A desktop where a screenshot of part of a window is taken, over and over. The window and the preview are pictures of
 * the real thing. Dragging over it with the mouse takes one of the page itself.
 */
export default function HeroDemo({ children }: { children: ReactNode }) {
  const { playing, toggle } = usePlayback();
  const { dragged, taken, clear, handlers } = useTrySnap();
  const scene = useRef<HTMLDivElement>(null);
  const shot = useRef<HTMLDivElement>(null);
  const demo = useRef<HTMLImageElement>(null);
  const about = t("f.select.t");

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
      <div ref={scene} className="desktop-scene">
        <div className="desktop-text">{children}</div>
        <div className="desktop-screen" role="img" aria-label={about} dir="ltr">
          <div className="desktop-window">
            <picture>
              <source media="(max-width: 640px)" srcSet={base + "hero-window-small.webp"} width={1000} height={621} />
              <img src={base + "hero-window.webp"} alt="" width={1600} height={609} draggable={false} />
            </picture>
            <span className="desktop-selection" />
            <span className="desktop-flash" />
            <svg className="desktop-cursor" viewBox="0 0 14 21" aria-hidden="true">
              <path d="M1 1v16l3.800-3.600 2.500 5.900 2.500-1.100-2.500-5.700h5.200z" fill="#fff" stroke="#000" strokeWidth="1.200" strokeLinejoin="round" />
            </svg>
          </div>
        </div>
      </div>
      {dragged && <span className="try-selection" style={{ left: dragged.x, top: dragged.y, width: dragged.w, height: dragged.h }} />}
      <Toast kind="demo"><img ref={demo} src={base + "hero-shot.webp"} alt="" width={990} height={568} draggable={false} /></Toast>
      {taken && <Toast key={`${taken.x} ${taken.y} ${taken.w} ${taken.h}`} kind="taken" onGone={clear}><div ref={shot} /></Toast>}
      <PlaybackButton playing={playing} toggle={toggle} about={about} />
    </section>
  );
}
