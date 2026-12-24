import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";
import { PlaybackButton, usePlayback } from "./Playback";
import HowTo from "./HowTo";
import { HeroBursts } from "./Patterns";
import Toast from "./Toast";
import { useTrySnap } from "./useTrySnap";
import { t } from "../i18n";

// The app fits a preview in 332 by 220, makes it at most twice as big, and leaves room for its buttons.
const WIDEST = 332, TALLEST = 220 / 332, MOST = 2, ROOM = { w: 152, h: 100 };

const files = `${import.meta.env.BASE_URL}assets/site/hero`;

/** What it is, and the app at work below. Dragging over it with the mouse takes a screenshot of the page itself. */
export default function HeroDemo({ children }: { children: ReactNode }) {
  const { playing, toggle } = usePlayback();
  const { dragged, taken, clear, handlers } = useTrySnap();
  const scene = useRef<HTMLDivElement>(null);
  const shot = useRef<HTMLDivElement>(null);
  const film = useRef<HTMLVideoElement>(null);

  // A phone that saves power does not play it by itself. Then the button does.
  useEffect(() => {
    if (playing) film.current!.play().catch(() => {});
    else film.current!.pause();
  }, [playing]);

  // The screenshot is a smaller copy of the page, moved so only the chosen area shows.
  useLayoutEffect(() => {
    if (!taken || !scene.current || !shot.current) return;
    const { width, height } = scene.current.getBoundingClientRect();
    const widest = Math.min(WIDEST, Math.max(200, width * 0.27));
    const scale = Math.min(widest / taken.w, (widest * TALLEST) / taken.h, MOST);
    const w = taken.w * scale, h = taken.h * scale;
    const copy = scene.current.cloneNode(true) as HTMLElement;
    copy.inert = true;
    // A copy of a video is empty, so it gets what the video shows now.
    const still = document.createElement("canvas");
    Object.assign(still, { width: 1800, height: 1200 }).getContext("2d")!.drawImage(film.current!, 0, 0, 1800, 1200);
    copy.querySelector("video")!.replaceWith(still);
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
        <div className="desktop-screen">
          <div className="picture hero-picture">
            <video ref={film} src={`${files}.mp4`} poster={`${files}-${playing ? "first" : "still"}.webp`} aria-label={t("f.select.t")} width={1800} height={1200} autoPlay={playing} muted loop playsInline disablePictureInPicture draggable={false} />
            <PlaybackButton playing={playing} toggle={toggle} about={t("f.select.t")} />
          </div>
        </div>
        <HowTo />
      </div>
      {dragged && <span className="try-selection" style={{ left: dragged.x, top: dragged.y, width: dragged.w, height: dragged.h }} />}
      {taken && <Toast key={`${taken.x} ${taken.y} ${taken.w} ${taken.h}`} onGone={clear}><div ref={shot} /></Toast>}
    </section>
  );
}
