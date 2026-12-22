import { useEffect, useRef, useState, type PointerEvent } from "react";

type Area = { x: number; y: number; w: number; h: number };
const SMALLEST = 24;
const SHOWN_MS = 6000;

const between = (a: { x: number; y: number }, b: { x: number; y: number }): Area => ({
  x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y),
});

/** Lets a visitor drag over an element with the mouse, and gives back the area. Fingers are left alone, because they scroll. */
export function useTrySnap() {
  const start = useRef<{ x: number; y: number } | null>(null);
  const [dragged, setDragged] = useState<Area | null>(null);
  const [taken, setTaken] = useState<Area | null>(null);

  useEffect(() => {
    if (!taken) return;
    const timer = setTimeout(() => setTaken(null), SHOWN_MS);
    return () => clearTimeout(timer);
  }, [taken]);

  const point = (e: PointerEvent<HTMLElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    return { x: Math.min(box.width, Math.max(0, e.clientX - box.left)), y: Math.min(box.height, Math.max(0, e.clientY - box.top)) };
  };
  const stop = () => {
    start.current = null;
    setDragged(null);
  };

  const handlers = {
    onPointerDown: (e: PointerEvent<HTMLElement>) => {
      if (e.pointerType !== "mouse" || e.button !== 0 || (e.target as Element).closest("a, button")) return;
      e.preventDefault();
      e.currentTarget.setPointerCapture(e.pointerId);
      start.current = point(e);
      setTaken(null);
    },
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      if (start.current) setDragged(between(start.current, point(e)));
    },
    onPointerUp: (e: PointerEvent<HTMLElement>) => {
      if (!start.current) return;
      const area = between(start.current, point(e));
      if (area.w >= SMALLEST && area.h >= SMALLEST) setTaken(area);
      stop();
    },
    onPointerCancel: stop,
  };
  return { dragged, taken, handlers };
}
