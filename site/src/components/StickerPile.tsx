import { useEffect, useRef } from "react";
import { Pile } from "./pile";
import { makeStickers } from "./stickers";

/** How much bigger a sticker is than the circle it rolls as, so they lie over each other. */
const OVERLAP = 1.3;

/** Stickers that fall onto the bottom of the section around it once it is seen. They can be grabbed, thrown and clicked. */
export default function StickerPile() {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current!, section = canvas.parentElement!, g = canvas.getContext("2d")!;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const pile = new Pile();
    let art: CanvasImageSource[] = [], waiting = 0, r = 0, frame = 0, last = 0, quiet = 0, next = 0, seen = false, down = { x: 0, y: 0 };

    const draw = () => {
      const scale = canvas.width / pile.width;
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.clearRect(0, 0, canvas.width, canvas.height);
      for (const body of pile.bodies) {
        const picture = art[body.art % art.length], half = body.r * OVERLAP;
        // It rolls, but only leans a little, so the logo can always be recognized.
        const lean = Math.sin(body.angle) * 0.18, turnX = Math.cos(lean) * scale, turnY = Math.sin(lean) * scale;
        g.setTransform(turnX, turnY, -turnY, turnX, body.x * scale, body.y * scale);
        g.drawImage(picture, -half, -half, half * 2, half * 2);
      }
    };

    const add = () => {
      // More in the middle than at the sides, and never into one that is still there: it would be shot away.
      const x = pile.width * (0.5 + (Math.random() + Math.random() + Math.random() - 1.5) * 0.36), y = -r * 2;
      if (pile.bodies.some((body) => Math.hypot(body.x - x, body.y - y) < r * 2.4)) return;
      waiting--;
      pile.drop(x, y, r * (0.86 + Math.random() * 0.3), next++);
    };

    const run = (now: number) => {
      const seconds = Math.min(0.032, (now - last) / 1000 || 0.016);
      last = now;
      if (waiting > 0) for (let n = Math.ceil(pile.width / 500); n > 0 && waiting > 0; n--) add();
      const speed = pile.step(seconds);
      draw();
      quiet = speed < 14 && !waiting && !pile.held ? quiet + 1 : 0;
      frame = seen && quiet < 30 ? requestAnimationFrame(run) : 0;
    };
    const wake = () => {
      quiet = 0;
      if (!frame && seen) {
        last = 0;
        frame = requestAnimationFrame(run);
      }
    };

    const fit = () => {
      const { width, height } = section.getBoundingClientRect();
      if (width === pile.width && height === pile.height) return;
      const first = !pile.width, sharp = Math.min(devicePixelRatio, 2);
      const lower = height - pile.height;
      Object.assign(pile, { width, height });
      canvas.width = Math.round(width * sharp);
      canvas.height = Math.round(height * sharp);
      if (first) {
        r = width < 700 ? 25 : 38;
        art = makeStickers(Math.round(r * 1.2 * OVERLAP * 2 * sharp));
        waiting = Math.min(130, Math.round((width * (width < 700 ? 170 : 215)) / (4 * r * r)));
        if (still) {
          while (waiting) {
            add();
            for (let n = 0; n < 3; n++) pile.step(0.016);
          }
          for (let n = 0; n < 240; n++) pile.step(0.016);
        }
      } else for (const body of pile.bodies) body.y += lower;
      draw();
      wake();
    };

    const point = (e: PointerEvent) => {
      const box = canvas.getBoundingClientRect();
      return { x: e.clientX - box.left, y: e.clientY - box.top };
    };
    const press = (e: PointerEvent) => {
      if (e.button) return;
      pile.hand = down = point(e);
      // A finger scrolls the page, so it taps stickers but does not carry them.
      if (e.pointerType !== "touch") {
        pile.held = pile.at(down.x, down.y);
        if (pile.held) {
          e.preventDefault();
          canvas.setPointerCapture(e.pointerId);
        }
      }
      wake();
    };
    const move = (e: PointerEvent) => {
      const at = point(e);
      if (pile.held) pile.hand = { x: Math.max(r, Math.min(pile.width - r, at.x)), y: Math.min(pile.height - r, at.y) };
      canvas.style.cursor = pile.held ? "grabbing" : pile.at(at.x, at.y) ? "grab" : "";
    };
    const release = (e: PointerEvent) => {
      const at = point(e);
      pile.held = null;
      canvas.style.cursor = "";
      if (e.type === "pointerup" && Math.hypot(at.x - down.x, at.y - down.y) < 6 && pile.at(at.x, at.y)) pile.burst(at.x, at.y + r, r * 7);
      wake();
    };

    const watcher = new IntersectionObserver(([entry]) => {
      seen = entry.isIntersecting;
      section.classList.toggle("seen", seen || section.classList.contains("seen"));
      if (seen) fit();
      wake();
    }, { threshold: 0.35 });
    const sizes = new ResizeObserver(() => pile.width && fit());
    watcher.observe(section);
    sizes.observe(section);
    canvas.addEventListener("pointerdown", press);
    canvas.addEventListener("pointermove", move);
    canvas.addEventListener("pointerup", release);
    canvas.addEventListener("pointercancel", release);
    return () => {
      cancelAnimationFrame(frame);
      watcher.disconnect();
      sizes.disconnect();
    };
  }, []);

  return <canvas ref={ref} className="pile" aria-hidden="true" />;
}
