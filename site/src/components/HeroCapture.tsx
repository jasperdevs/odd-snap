import { useEffect, useRef, type ReactNode } from "react";

// The hero is a 1920x1504 stage (night sky + the "OddSnap!" scene) scaled to the
// page width. On a loop, a cursor glides in, opens the capture overlay, drags a
// selection, snaps it, and the "Screenshot saved" toast pops up.
// The art is 3200 wide; the important part is the centred 1920 "core", which
// always stays fully visible. Extra sky/hills on the sides fill wider windows.
const W = 3200;
const CORE = 1920;
const OX = (W - CORE) / 2;
const H = 1504;
const SEL = { x0: OX + 110, y0: 730, x1: OX + 1810, y1: 1404 };
const LOOP = 11000;

type P = { x: number; y: number };
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp01 = (t: number) => Math.min(1, Math.max(0, t));
const easeInOut = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
const easeOut = (t: number) => 1 - Math.pow(1 - t, 3);
const span = (t: number, a: number, b: number) => clamp01((t - a) / (b - a));
const move = (a: P, b: P, k: number): P => ({ x: lerp(a.x, b.x, k), y: lerp(a.y, b.y, k) });
// Springy pop for the toast: overshoots a little, then settles.
const pop = (t: number) => (t >= 1 ? 1 : 1 - Math.cos(t * Math.PI * 2.2) * Math.exp(-t * 6));

const OFF: P = { x: OX + 2080, y: 1640 };
const MID: P = { x: OX + 1240, y: 1120 };
const START: P = { x: SEL.x0, y: SEL.y0 };
const END: P = { x: SEL.x1, y: SEL.y1 };
const TOAST_CHIP: P = { x: OX + 1790, y: 1404 };

function cursorAt(t: number): P {
  if (t < 900) return OFF;
  if (t < 1900) return move(OFF, MID, easeOut(span(t, 900, 1900)));
  if (t < 2150) return MID;
  if (t < 2900) return move(MID, START, easeInOut(span(t, 2150, 2900)));
  if (t < 3000) return START;
  if (t < 4300) return move(START, END, easeInOut(span(t, 3000, 4300)));
  if (t < 5300) return END;
  if (t < 6300) return move(END, TOAST_CHIP, easeInOut(span(t, 5300, 6300)));
  if (t < 8700) return TOAST_CHIP;
  if (t < 9700) return move(TOAST_CHIP, OFF, easeInOut(span(t, 8700, 9700)));
  return OFF;
}

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg viewBox="0 0 24 24" className="h-[44px] w-[44px]" fill="none" stroke="#f2f2f2" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      {children}
    </svg>
  );
}

export default function HeroCapture({ children }: { children?: ReactNode }) {
  const wrap = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const dim = useRef<HTMLDivElement>(null);
  const sel = useRef<HTMLDivElement>(null);
  const size = useRef<HTMLDivElement>(null);
  const toolbar = useRef<HTMLDivElement>(null);
  const cursor = useRef<HTMLDivElement>(null);
  const flash = useRef<HTMLDivElement>(null);
  const toast = useRef<HTMLDivElement>(null);

  // Scale the fixed stage to the available width.
  useEffect(() => {
    const el = wrap.current;
    const st = stage.current;
    if (!el || !st) return;
    // Fit the core to the window like a normal section: never wider than the
    // page, never taller than the viewport below the header.
    const fit = () => {
      const header = document.querySelector("header")?.getBoundingClientRect().height ?? 56;
      const s = Math.min(el.clientWidth / CORE, Math.max(320, window.innerHeight - header) / H);
      st.style.transform = `translateX(${(el.clientWidth - W * s) / 2}px) scale(${s})`;
      el.style.height = `${H * s}px`;
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    window.addEventListener("resize", fit);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", fit);
    };
  }, []);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let raf = 0;
    let visible = true;
    let origin = performance.now();

    const frame = (now: number) => {
      const t = (now - origin) % LOOP;
      const c = cursorAt(t);

      // Overlay: dims the screen, then cuts a hole for the selection while dragging.
      const overlayIn = easeOut(span(t, 1900, 2150));
      const overlayOut = span(t, 4450, 4600);
      const overlay = t < 1900 || t > 4600 ? 0 : overlayIn * (1 - overlayOut);
      const dragging = t >= 3000 && t < 4450;
      const x0 = SEL.x0, y0 = SEL.y0;
      const x1 = dragging ? Math.max(x0 + 1, c.x) : x0, y1 = dragging ? Math.max(y0 + 1, c.y) : y0;

      if (dim.current) {
        dim.current.style.opacity = String(overlay);
        dim.current.style.clipPath = dragging
          ? `polygon(0 0,100% 0,100% 100%,0 100%,0 0,${x0}px ${y0}px,${x0}px ${y1}px,${x1}px ${y1}px,${x1}px ${y0}px,${x0}px ${y0}px)`
          : "none";
      }
      if (sel.current) {
        sel.current.style.opacity = dragging ? String(1 - overlayOut) : "0";
        Object.assign(sel.current.style, { left: `${x0}px`, top: `${y0}px`, width: `${x1 - x0}px`, height: `${y1 - y0}px` });
      }
      if (size.current) {
        size.current.style.opacity = dragging ? "1" : "0";
        size.current.style.top = `${y1 + 16}px`;
        size.current.style.left = `${(x0 + x1) / 2}px`;
        size.current.textContent = `${Math.round(x1 - x0)} × ${Math.round(y1 - y0)}`;
      }
      if (toolbar.current) {
        toolbar.current.style.opacity = String(overlay);
        toolbar.current.style.transform = `translate(-50%, ${lerp(-40, 0, overlayIn)}px)`;
      }
      if (cursor.current) {
        const pressed = t >= 2900 && t < 4350;
        cursor.current.style.transform = `translate(${c.x}px, ${c.y}px) scale(${pressed ? 0.9 : 1})`;
      }
      if (flash.current) {
        const f = span(t, 4330, 4600);
        flash.current.style.opacity = t >= 4330 && t < 4600 ? String(Math.sin(f * Math.PI) * 0.85) : "0";
      }
      if (toast.current) {
        const inK = pop(span(t, 4550, 5200));
        const outK = easeInOut(span(t, 8600, 9100));
        const shown = t >= 4550 && t < 9100;
        toast.current.style.opacity = shown ? String(Math.min(1, span(t, 4550, 4700)) * (1 - outK)) : "0";
        toast.current.style.transform = `translate(${outK * 560}px, ${(1 - inK) * 140}px) scale(${0.85 + 0.15 * inK})`;
        const hover = t >= 6300 && t < 8700;
        toast.current.dataset.hover = hover ? "1" : "0";
      }

      if (visible) raf = requestAnimationFrame(frame);
    };

    const start = () => {
      if (raf) return;
      raf = requestAnimationFrame(frame);
    };
    const stop = () => {
      cancelAnimationFrame(raf);
      raf = 0;
    };

    const io = new IntersectionObserver(([e]) => {
      visible = e.isIntersecting && !document.hidden;
      if (visible) {
        origin = performance.now();
        start();
      } else stop();
    });
    if (wrap.current) io.observe(wrap.current);
    const onVis = () => {
      visible = !document.hidden;
      if (visible) start();
      else stop();
    };
    document.addEventListener("visibilitychange", onVis);
    start();
    return () => {
      stop();
      io.disconnect();
      document.removeEventListener("visibilitychange", onVis);
    };
  }, []);

  const base = import.meta.env.BASE_URL + "assets/site/";
  const k = 200 / (SEL.x1 - SEL.x0);

  return (
    <div ref={wrap} className="relative w-full overflow-hidden bg-[#1D55C8]">
      <div ref={stage} className="absolute left-0 top-0 origin-top-left" style={{ width: W, height: H }}>
        <img src={base + "hero-scene.png?v=3"} alt="" width={W} height={H} className="absolute inset-0 h-full w-full" style={{ imageRendering: "pixelated" }} fetchPriority="high" />

        {children}

        <div ref={dim} aria-hidden="true" className="pointer-events-none absolute inset-0 bg-black/40 opacity-0" />
        <div ref={sel} aria-hidden="true" className="pointer-events-none absolute opacity-0 outline-[5px] outline-dashed outline-white" style={{ outlineOffset: -2 }}>
          <div ref={flash} className="absolute inset-0 bg-white opacity-0" />
        </div>
        <div ref={size} aria-hidden="true" className="pointer-events-none absolute -translate-x-1/2 rounded-[16px] bg-[#1c1c1c]/95 px-6 py-2 text-[38px] text-white opacity-0" style={{ fontFamily: '"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif' }} />

        <div ref={toolbar} aria-hidden="true" className="pointer-events-none absolute left-1/2 top-[578px] flex h-[124px] items-center gap-[6px] rounded-[30px] bg-[#202020] px-[22px] opacity-0 shadow-[0_0_0_1.5px_rgba(255,255,255,.1),0_18px_40px_rgba(0,0,0,.45)]">
          <span className="grid h-[84px] w-[92px] place-items-center rounded-[18px] bg-[#3a3a3a]"><Icon><path d="M6 2v14a2 2 0 0 0 2 2h14" /><path d="M2 6h14a2 2 0 0 1 2 2v14" /></Icon></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><rect x="7" y="7" width="10" height="10" rx="2" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3" /></Icon></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M12 3c5 0 8.5 3 8.5 7s-3.5 6.5-8.5 6.5S3.5 14 3.5 10 7 3 12 3z" /><path d="M8 16c-1 1.6-.4 3.4 1.4 3.6 1.4.2 2.6-.8 2.6-2.1" /></Icon></span>
          <span className="mx-[10px] h-[62px] w-[2px] bg-white/15" />
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2" /><path d="M7.5 8.5h9M7.5 12h9M7.5 15.5h6" /></Icon></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M14 21H7a4 4 0 0 1-4-4V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4v7z" /><path d="M14 21v-3a4 4 0 0 1 4-4h3" /><path d="M9 9.5v.5M15 9.5v.5" /></Icon></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M3 8V5a2 2 0 0 1 2-2h3M16 3h3a2 2 0 0 1 2 2v3M21 16v3a2 2 0 0 1-2 2h-3M8 21H5a2 2 0 0 1-2-2v-3" /><rect x="8" y="8" width="8" height="8" rx="1.5" /></Icon></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M12 3a9 9 0 0 0 0 18c1.2 0 1.6-.9 1.2-1.8-.6-1.2.2-2.4 1.5-2.4H17a4 4 0 0 0 4-4c0-5-4-9.8-9-9.8z" /><circle cx="7.5" cy="11" r="1" /><circle cx="10.5" cy="7" r="1" /><circle cx="15.5" cy="7.5" r="1" /></Icon></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M4 12h.01M12 12h.01M20 12h.01" strokeWidth="3" /></Icon></span>
          <span className="mx-[10px] h-[62px] w-[2px] bg-white/15" />
          <span className="grid h-[84px] w-[92px] place-items-center"><span className="h-[44px] w-[44px] rounded-full bg-[#E81123]" /></span>
          <span className="grid h-[84px] w-[92px] place-items-center"><Icon><path d="M6 6l12 12M18 6L6 18" /></Icon></span>
        </div>

        <div
          ref={toast}
          aria-hidden="true"
          className="group pointer-events-none absolute bottom-[40px] right-[680px] flex w-[560px] items-center gap-[24px] rounded-[22px] bg-[#202020] p-[22px] text-white opacity-0 shadow-[0_0_0_1.5px_rgba(255,255,255,.1),0_24px_60px_rgba(0,0,0,.5)]"
          style={{ fontFamily: '"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif', transformOrigin: "100% 100%" }}
        >
          <span
            className="h-[110px] w-[200px] shrink-0 rounded-[12px] bg-no-repeat"
            style={{
              backgroundImage: `url(${base}hero-scene.png?v=3)`,
              backgroundSize: `${W * k}px ${H * k}px`,
              backgroundPosition: `${-SEL.x0 * k}px ${-SEL.y0 * k - (110 - (SEL.y1 - SEL.y0) * k) / 2}px`,
            }}
          />
          <span className="flex-1">
            <span className="block text-[32px] font-semibold leading-tight">Screenshot saved</span>
            <span className="block text-[24px] text-white/60">Copied to clipboard</span>
          </span>
          <span className="rounded-[12px] bg-[#2d2d2d] px-[20px] py-[12px] text-[24px] transition-colors group-data-[hover=1]:bg-[#3d3d3d]">Upload</span>
        </div>

        <div ref={cursor} aria-hidden="true" className="pointer-events-none absolute left-0 top-0" style={{ transform: `translate(${OFF.x}px, ${OFF.y}px)`, transformOrigin: "0 0" }}>
          <svg width="58" height="86" viewBox="0 0 20 30" style={{ filter: "drop-shadow(0 3px 3px rgba(0,0,0,.45))" }}>
            <path d="M1 1 L1 23 L6.5 17.8 L10.2 26.5 L13.8 25 L10.2 16.6 L17.5 16.6 Z" fill="#fff" stroke="#000" strokeWidth="1.4" strokeLinejoin="round" />
          </svg>
        </div>
      </div>
    </div>
  );
}
