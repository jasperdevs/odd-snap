import { useEffect, useRef, type ReactNode } from "react";

// Animated hero. A fixed stage (3200x1504) is scaled to fit the window; the
// centred 1920px "core" always stays visible and the wide art fills the sides.
// Loop: the cursor types "OddSnap!", stamps a star and a smiley, draws an
// underline, then captures it all with the overlay and the saved toast pops up.
const W = 3200;
const CORE = 1920;
const OX = (W - CORE) / 2;
const H = 1504;
const SKY = 544; // the night-sky band above the landscape
const SEL = { x0: OX + 300, y0: SKY + 300, x1: OX + 1620, y1: SKY + 800 };
const TEXT_ROOM = SKY + 210; // leaves a gap above the captured area
const TITLE_TOP = SKY + 420;
const TITLE = "OddSnap!";
const LINE = { x0: OX + 560, x1: OX + 1360, y: SKY + 680 };
const STAR = { x: OX + 420, y: SKY + 505 };
const SMILE = { x: OX + 1500, y: SKY + 500 };
const LOOP = 12200;

// Timeline (ms)
const T = {
  type: [300, 1700],
  toStar: [1800, 2400],
  star: 2400,
  toSmile: [2500, 3100],
  smile: 3100,
  toLine: [3200, 3800],
  line: [3800, 4600],
  overlayIn: [4700, 4950],
  toStart: [4950, 5700],
  drag: [5800, 7100],
  flash: [7080, 7350],
  overlayOut: [7250, 7400],
  toastIn: [7350, 8000],
  toChip: [8100, 9100],
  toastOut: [10600, 11100],
  leave: [10600, 11600],
  reset: [11400, 11900],
} as const;

type P = { x: number; y: number };
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp01 = (t: number) => Math.min(1, Math.max(0, t));
const easeInOut = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
const easeOut = (t: number) => 1 - Math.pow(1 - t, 3);
const span = (t: number, [a, b]: readonly [number, number]) => clamp01((t - a) / (b - a));
const move = (a: P, b: P, k: number): P => ({ x: lerp(a.x, b.x, k), y: lerp(a.y, b.y, k) });
// Springy pop: overshoots a little, then settles.
const pop = (t: number) => (t <= 0 ? 0 : t >= 1 ? 1 : 1 - Math.cos(t * Math.PI * 2.2) * Math.exp(-t * 6));

const OFF: P = { x: OX + 2120, y: 1640 };
const START: P = { x: SEL.x0, y: SEL.y0 };
const END: P = { x: SEL.x1, y: SEL.y1 };
const TOAST_CHIP: P = { x: OX + 1880 - 40 - 0.8 * 210, y: H - 40 - 0.8 * 62 };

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
  const content = useRef<HTMLDivElement>(null);
  const chars = useRef<(HTMLSpanElement | null)[]>([]);
  const star = useRef<HTMLSpanElement>(null);
  const smile = useRef<HTMLSpanElement>(null);
  const lineDark = useRef<SVGPathElement>(null);
  const lineGreen = useRef<SVGPathElement>(null);
  const art = useRef<HTMLDivElement>(null);
  const dim = useRef<HTMLDivElement>(null);
  const sel = useRef<HTMLDivElement>(null);
  const flash = useRef<HTMLDivElement>(null);
  const size = useRef<HTMLDivElement>(null);
  const toolbar = useRef<HTMLDivElement>(null);
  const cursor = useRef<HTMLDivElement>(null);
  const arrow = useRef<SVGSVGElement>(null);
  const ibeam = useRef<SVGSVGElement>(null);
  const toast = useRef<HTMLDivElement>(null);
  const toastBar = useRef<HTMLDivElement>(null);

  // Scale the stage to fit the window like a normal section. The title and buttons
  // keep their own size, and narrow windows get extra night sky to make room for them.
  useEffect(() => {
    const el = wrap.current;
    const st = stage.current;
    const text = content.current;
    if (!el || !st || !text) return;
    const fit = () => {
      const header = document.querySelector("header")?.getBoundingClientRect().height ?? 56;
      const s = Math.min(el.clientWidth / CORE, Math.max(320, window.innerHeight - header) / H);
      const room = TEXT_ROOM * s;
      const extra = Math.max(0, text.offsetHeight - room);
      st.style.transform = `translate(${(el.clientWidth - W * s) / 2}px, ${extra}px) scale(${s})`;
      el.style.height = `${H * s + extra}px`;
      text.style.width = `${el.clientWidth}px`;
      text.style.transform = `translateX(-50%) scale(${1 / s})`;
      text.style.top = `${(Math.max(0, room - text.offsetHeight) / 2 - extra) / s}px`;
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    ro.observe(text);
    window.addEventListener("resize", fit);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", fit);
    };
  }, []);

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const fixedTime = params.has("hero-t") ? Number(params.get("hero-t")) : null;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const lineLen = lineGreen.current?.getTotalLength() ?? 1100;
    [lineDark.current, lineGreen.current].forEach((p) => p && (p.style.strokeDasharray = `${lineLen}`));

    // Right edge of each typed letter, in stage coordinates (re-measured after fonts load).
    let charEdges: number[] = [];
    const measure = () => {
      charEdges = chars.current.map((c) => (c ? OX + c.offsetLeft + c.offsetWidth : OX + 960));
    };
    measure();
    document.fonts?.ready.then(measure);

    const textY = TITLE_TOP + 110;
    const textStart = (): P => ({ x: (charEdges[0] ?? OX + 520) - (chars.current[0]?.offsetWidth ?? 0), y: textY });
    const typed = (t: number) => Math.floor(span(t, T.type) * TITLE.length + 1e-6);

    const cursorAt = (t: number): P => {
      // Starts at the text, ready to type; the loop ends by gliding back here.
      if (t < T.type[0]) return textStart();
      if (t < T.type[1]) {
        const n = typed(t);
        return n === 0 ? textStart() : { x: charEdges[Math.min(n, TITLE.length) - 1] + 8, y: textY };
      }
      const afterText: P = { x: (charEdges[TITLE.length - 1] ?? OX + 1450) + 8, y: textY };
      if (t < T.toStar[0]) return afterText;
      if (t < T.toStar[1]) return move(afterText, STAR, easeInOut(span(t, T.toStar)));
      if (t < T.toSmile[0]) return STAR;
      if (t < T.toSmile[1]) return move(STAR, SMILE, easeInOut(span(t, T.toSmile)));
      const lineStart: P = { x: LINE.x0, y: LINE.y };
      const lineEnd: P = { x: LINE.x1, y: LINE.y };
      if (t < T.toLine[0]) return SMILE;
      if (t < T.toLine[1]) return move(SMILE, lineStart, easeInOut(span(t, T.toLine)));
      if (t < T.line[1]) return move(lineStart, lineEnd, easeInOut(span(t, T.line)));
      if (t < T.toStart[0]) return lineEnd;
      if (t < T.toStart[1]) return move(lineEnd, START, easeInOut(span(t, T.toStart)));
      if (t < T.drag[0]) return START;
      if (t < T.drag[1]) return move(START, END, easeInOut(span(t, T.drag)));
      if (t < T.toChip[0]) return END;
      if (t < T.toChip[1]) return move(END, TOAST_CHIP, easeInOut(span(t, T.toChip)));
      if (t < T.leave[0]) return TOAST_CHIP;
      if (t < T.leave[1]) return move(TOAST_CHIP, textStart(), easeInOut(span(t, T.leave)));
      return textStart();
    };

    const render = (t: number) => {
      // Annotations: typed title, stamped emoji, drawn underline; all fade at reset.
      if (art.current) art.current.style.opacity = String(1 - span(t, T.reset));
      const n = typed(t);
      chars.current.forEach((c, i) => {
        if (!c) return;
        const appearAt = T.type[0] + (i * (T.type[1] - T.type[0])) / TITLE.length;
        const k = i < n || t >= T.type[1] ? pop(clamp01((t - appearAt) / 260)) : 0;
        c.style.opacity = k > 0 ? "1" : "0";
        c.style.transform = `translateY(${(1 - k) * 30}px) scale(${0.6 + 0.4 * k})`;
      });
      const stamp = (el: HTMLElement | null, at: number, rot: number) => {
        if (!el) return;
        const k = pop(clamp01((t - at) / 450));
        el.style.opacity = t >= at ? "1" : "0";
        el.style.transform = `translate(-50%, -50%) rotate(${rot * k}deg) scale(${k})`;
      };
      stamp(star.current, T.star, -10);
      stamp(smile.current, T.smile, 10);
      const drawn = easeInOut(span(t, T.line));
      [lineDark.current, lineGreen.current].forEach((p) => p && (p.style.strokeDashoffset = String(lineLen * (1 - drawn))));

      // Capture overlay.
      const overlayIn = easeOut(span(t, T.overlayIn));
      const overlayOut = span(t, T.overlayOut);
      const overlay = t < T.overlayIn[0] || t > T.overlayOut[1] ? 0 : overlayIn * (1 - overlayOut);
      const c = cursorAt(t);
      const dragging = t >= T.drag[0] && t < T.overlayOut[1];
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
        size.current.style.opacity = dragging ? String(1 - overlayOut) : "0";
        size.current.style.top = `${y1 + 16}px`;
        size.current.style.left = `${(x0 + x1) / 2}px`;
        size.current.textContent = `${Math.round(x1 - x0)} × ${Math.round(y1 - y0)}`;
      }
      if (toolbar.current) {
        toolbar.current.style.opacity = String(overlay);
        toolbar.current.style.transform = `translate(-50%, ${lerp(-40, 0, overlayIn)}px) scale(0.8)`;
      }
      if (flash.current) {
        const f = span(t, T.flash);
        flash.current.style.opacity = t >= T.flash[0] && t < T.flash[1] ? String(Math.sin(f * Math.PI) * 0.85) : "0";
      }
      if (toast.current) {
        const inK = pop(span(t, T.toastIn));
        const outK = easeInOut(span(t, T.toastOut));
        const shown = t >= T.toastIn[0] && t < T.toastOut[1];
        toast.current.style.opacity = shown ? String(span(t, [T.toastIn[0], T.toastIn[0] + 150]) * (1 - outK)) : "0";
        toast.current.style.transform = `translate(${outK * 560}px, ${(1 - inK) * 140}px) scale(${0.8 * (0.85 + 0.15 * inK)})`;
        toast.current.dataset.hover = t >= T.toChip[1] && t < T.leave[0] ? "1" : "0";
        if (toastBar.current) toastBar.current.style.transform = `scaleX(${1 - span(t, [T.toastIn[1], T.toastOut[0]])})`;
      }

      // Cursor: text I-beam while typing, arrow otherwise; presses on clicks and drags.
      const typing = t < T.type[1] + 100 || t >= T.leave[1];
      if (arrow.current) arrow.current.style.display = typing ? "none" : "block";
      if (ibeam.current) ibeam.current.style.display = typing ? "block" : "none";
      if (cursor.current) {
        const pressed = (t >= T.drag[0] - 100 && t < T.flash[0]) || (t >= T.line[0] && t < T.line[1]);
        const tap = [T.star, T.smile].some((at) => t >= at - 80 && t < at + 80);
        cursor.current.style.transform = `translate(${c.x}px, ${c.y}px) scale(${pressed || tap ? 0.9 : 1})`;
      }
    };

    // ?hero-t=<ms> draws one exact moment (used to export the README GIF).
    if (fixedTime !== null && Number.isFinite(fixedTime)) {
      const draw = () => {
        measure();
        render(fixedTime);
        document.documentElement.dataset.heroReady = "1";
      };
      draw();
      document.fonts?.ready.then(draw);
      return;
    }

    if (reduced) {
      render(T.line[1] + 100); // finished art, no overlay or cursor movement
      return;
    }

    let raf = 0;
    let origin = performance.now();
    const frame = (now: number) => {
      render((now - origin) % LOOP);
      raf = requestAnimationFrame(frame);
    };
    const start = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };
    const stop = () => {
      cancelAnimationFrame(raf);
      raf = 0;
    };
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting && !document.hidden) {
        origin = performance.now();
        start();
      } else stop();
    });
    if (wrap.current) io.observe(wrap.current);
    const onVis = () => (document.hidden ? stop() : start());
    document.addEventListener("visibilitychange", onVis);
    start();
    return () => {
      stop();
      io.disconnect();
      document.removeEventListener("visibilitychange", onVis);
    };
  }, []);

  const base = import.meta.env.BASE_URL + "assets/site/";
  // The site uses a plain sky; the exported README GIF keeps the hills.
  const gif = typeof window !== "undefined" && new URLSearchParams(window.location.search).has("hero-gif");
  const scene = base + (gif ? "hero-scene-hills.png?v=5" : "hero-sky.png?v=5");
  // Thumbnail scale: cover a 248x140 frame with the captured region.
  const kt = Math.max(248 / (SEL.x1 - SEL.x0), 140 / (SEL.y1 - SEL.y0));
  const ui = { fontFamily: '"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif' };
  const linePath = `M${LINE.x0} ${LINE.y} C ${OX + 790} ${LINE.y + 14}, ${OX + 1130} ${LINE.y + 14}, ${LINE.x1} ${LINE.y}`;
  const emojiFont = '"Segoe UI Emoji","Apple Color Emoji","Noto Color Emoji",sans-serif';

  return (
    <div ref={wrap} className="relative w-full overflow-hidden bg-[#081536]">
      <div ref={stage} className="absolute left-0 top-0 origin-top-left" style={{ width: W, height: H }}>
        <img src={scene} alt="" width={W} height={H} className="absolute inset-0 h-full w-full" fetchPriority="high" />

        <div ref={content} className="absolute left-1/2 origin-top">{children}</div>

        {/* Annotations, drawn live */}
        <div ref={art} aria-hidden="true" className="pointer-events-none absolute inset-0">
          <svg className="absolute inset-0" width={W} height={H} viewBox={`0 0 ${W} ${H}`} fill="none" strokeLinecap="round">
            <path ref={lineDark} d={linePath} stroke="#0E3B0E" strokeWidth="19" />
            <path ref={lineGreen} d={linePath} stroke="#2EC33A" strokeWidth="11" />
          </svg>
          <div
            className="absolute text-center normal-case"
            style={{
              left: OX,
              width: CORE,
              top: TITLE_TOP,
              font: '900 170px/1 "Segoe UI Black","Segoe UI Variable Display","Segoe UI",sans-serif',
              color: "#EF1B1B",
              letterSpacing: "-4px",
              WebkitTextStroke: "12px #fff",
              paintOrder: "stroke fill",
              filter: "drop-shadow(0 8px 0 rgba(20,24,68,.35))",
            }}
          >
            {[...TITLE].map((ch, i) => (
              <span key={i} ref={(el) => { chars.current[i] = el; }} className="inline-block opacity-0">
                {ch}
              </span>
            ))}
          </div>
          <span ref={star} className="absolute text-[112px] leading-none opacity-0" style={{ left: STAR.x, top: STAR.y, fontFamily: emojiFont }}>🌟</span>
          <span ref={smile} className="absolute text-[120px] leading-none opacity-0" style={{ left: SMILE.x, top: SMILE.y, fontFamily: emojiFont }}>😃</span>
        </div>

        {/* Capture overlay */}
        <div ref={dim} aria-hidden="true" className="pointer-events-none absolute inset-x-0 -top-[3000px] bottom-0 bg-black/40 opacity-0" />
        <div ref={sel} aria-hidden="true" className="pointer-events-none absolute opacity-0 outline-[5px] outline-dashed outline-white" style={{ outlineOffset: -2 }}>
          <div ref={flash} className="absolute inset-0 bg-white opacity-0" />
        </div>
        <div ref={size} aria-hidden="true" className="pointer-events-none absolute -translate-x-1/2 normal-case rounded-[16px] bg-[#1c1c1c]/95 px-6 py-2 text-[30px] text-white opacity-0" style={ui} />

        <div ref={toolbar} aria-hidden="true" className="pointer-events-none absolute left-1/2 flex h-[124px] items-center gap-[6px] rounded-[30px] bg-[#202020] px-[22px] opacity-0 shadow-[0_0_0_1.5px_rgba(255,255,255,.1),0_18px_40px_rgba(0,0,0,.45)]" style={{ top: SEL.y0 - 128, transformOrigin: "50% 0" }}>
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
          className="group pointer-events-none absolute bottom-[40px] w-[720px] overflow-hidden rounded-[24px] border-[1.5px] border-white/10 bg-[#262626] text-white normal-case opacity-0 shadow-[0_30px_70px_rgba(0,0,0,.45)]"
          style={{ ...ui, right: OX + 40, transformOrigin: "100% 100%" }}
        >
          <div className="flex items-center gap-[26px] p-[24px]">
            <span
              className="relative h-[140px] w-[248px] shrink-0 overflow-hidden rounded-[14px] border-[1.5px] border-white/15 bg-cover bg-no-repeat"
              style={{ backgroundImage: `url(${scene})`, backgroundSize: `${W * kt}px ${H * kt}px`, backgroundPosition: `${-SEL.x0 * kt - ((SEL.x1 - SEL.x0) * kt - 248) / 2}px ${-SEL.y0 * kt}px` }}
            >
              <span className="absolute left-1/2 top-[38%] -translate-x-1/2 -translate-y-1/2 whitespace-nowrap text-[34px] text-[#EF1B1B] [-webkit-text-stroke:3px_#fff] [paint-order:stroke_fill]" style={{ font: '900 34px/1 "Segoe UI Black","Segoe UI",sans-serif' }}>
                OddSnap!
              </span>
              <span className="absolute left-[30%] right-[30%] top-[66%] h-[5px] rounded-full bg-[#2EC33A] shadow-[0_0_0_2px_#0E3B0E]" />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-[34px] font-semibold leading-tight">Screenshot saved</span>
              <span className="mt-[6px] flex items-center gap-[10px] text-[24px] text-white/65">
                <svg viewBox="0 0 24 24" className="h-[26px] w-[26px]" fill="none" stroke="#4ADE80" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
                Copied to clipboard
              </span>
              <span className="mt-[18px] flex gap-[12px]">
                <span className="rounded-[12px] bg-white/10 px-[22px] py-[10px] text-[24px]">Copy</span>
                <span className="rounded-[12px] bg-white/10 px-[22px] py-[10px] text-[24px] transition-colors group-data-[hover=1]:bg-white/25">Upload</span>
              </span>
            </span>
          </div>
          <div ref={toastBar} className="h-[5px] origin-left bg-white/45" />
        </div>

        <div ref={cursor} aria-hidden="true" className="pointer-events-none absolute left-0 top-0" style={{ transform: `translate(${OFF.x}px, ${OFF.y}px)`, transformOrigin: "0 0" }}>
          <svg ref={arrow} width="58" height="86" viewBox="0 0 20 30" style={{ filter: "drop-shadow(0 3px 3px rgba(0,0,0,.45))" }}>
            <path d="M1 1 L1 23 L6.5 17.8 L10.2 26.5 L13.8 25 L10.2 16.6 L17.5 16.6 Z" fill="#fff" stroke="#000" strokeWidth="1.4" strokeLinejoin="round" />
          </svg>
          <svg ref={ibeam} width="40" height="120" viewBox="0 0 14 42" className="-translate-x-1/2 -translate-y-1/2" style={{ display: "none", filter: "drop-shadow(0 2px 2px rgba(0,0,0,.4))" }}>
            <path d="M2 2 h4 a3 3 0 0 1 1 1 a3 3 0 0 1 1-1 h4 M7 3 v36 M2 40 h4 a3 3 0 0 0 1-1 a3 3 0 0 0 1 1 h4" stroke="#fff" strokeWidth="4" strokeLinecap="round" fill="none" />
            <path d="M2 2 h4 a3 3 0 0 1 1 1 a3 3 0 0 1 1-1 h4 M7 3 v36 M2 40 h4 a3 3 0 0 0 1-1 a3 3 0 0 0 1 1 h4" stroke="#111" strokeWidth="1.8" strokeLinecap="round" fill="none" />
          </svg>
        </div>
      </div>
    </div>
  );
}
