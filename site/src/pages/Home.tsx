import { useEffect, useState } from "react";
import { useReleases } from "../hooks/useReleases";
import HeroCapture from "../components/HeroCapture";

const features = [
  "region capture",
  "active window capture",
  "delay timer",
  "step numbers",
  "emoji & ruler",
  "blur & highlight",
  "magnifier",
  "installed windows ocr languages",
  "argos offline translate",
  "qr/barcode scanner",
  "tray menu",
  "global hotkeys",
  "multi-monitor",
  "png, jpeg, bmp",
  "15/24/30/60 fps recording",
  "mic + desktop audio",
  "start with windows",
  "auto-updates",
  "gpl-3.0 licensed",
];

const showcase = [
  { title: "annotate", desc: "arrows, text, shapes, blur, highlights, freehand, step numbers, emoji, and ruler with undo/redo.", img: "promo.png", alt: "Drawing on the screen with the capture toolbar open", w: 1920, h: 1080 },
  { title: "text & colors", desc: "any installed font, with outline, shadow, and background. pick any color and save the ones you like.", img: "text.webp", alt: "Text on the screen with its formatting bar and color picker", w: 1200, h: 800 },
  { title: "ocr & translate", desc: "extract text using the ocr languages installed in windows. translate locally with argos or online with google.", img: "ocr.webp", alt: "The text capture window with recognized text and its French translation", w: 1200, h: 862 },
  { title: "stickers", desc: "remove backgrounds locally with 4 ai models. add stroke and shadow finishing, save as transparent png.", img: "stickers.webp", alt: "A photo of a dog, and a preview of the same dog cut out as a sticker", w: 1200, h: 800 },
  { title: "record", desc: "save as gif, mp4, webm, or mkv. microphone and desktop audio at 15/24/30/60 fps. gif works right away, the video formats need ffmpeg.", img: "recording.webp", alt: "A red outline around the recorded area with stop and discard buttons", w: 960, h: 640 },
  { title: "scrolling capture", desc: "select an area and scroll. the frames are joined into one tall screenshot.", img: "scrolling.webp", alt: "A long page being captured while it scrolls", w: 1080, h: 720 },
  { title: "color picker", desc: "pick any color on screen with a magnified preview. the hex value goes to your clipboard.", img: "color-picker.webp", alt: "A magnifier showing the color under the pointer", w: 1200, h: 800 },
  { title: "search", desc: "find past screenshots by filename or by the text inside them.", img: "search.webp", alt: "Capture history filtered by a search", w: 1200, h: 871 },
  { title: "recent captures", desc: "a small window with your latest captures, ready to copy again.", img: "recent.webp", alt: "The recent captures window", w: 1200, h: 825 },
  { title: "uploads", desc: "21 destinations: imgur, s3/r2/b2, dropbox, github, onedrive, immich, webdav, and more.", img: "uploads.webp", alt: "The list of upload services", w: 1200, h: 871 },
  { title: "ai redirects", desc: "open chatgpt, claude, gemini, or google lens right after capture. image stays pinned and ready to drop in.", img: "ai-redirects.webp", alt: "The list of AI tools", w: 1200, h: 871 },
];

const faq = [
  { q: "what is oddsnap?", a: "oddsnap is a free, open-source screenshot and screen recording tool for windows. it replaces tools like sharex with a clean, modern interface." },
  { q: "is oddsnap free?", a: "yes, completely free and open source under the gpl-3.0 license. no ads, no tracking, no premium tiers." },
  { q: "does oddsnap work offline?", a: "core capture, annotation, windows ocr, color picking, and gif recording work offline. video recording needs ffmpeg installed locally. uploads, cloud processing, google translate, ai redirects, updates, and optional model installation use the internet." },
  { q: "what windows versions are supported?", a: "windows 10 (version 2004 or newer) and windows 11, on x64, arm64, and x86." },
  { q: "how does ocr work?", a: "oddsnap uses the windows built-in ocr engine. no downloads or setup needed. it supports all languages installed in your windows language settings." },
  { q: "can i upload screenshots automatically?", a: "yes. oddsnap supports auto-upload to 21 destinations: imgur, imgbb, catbox, litterbox, gyazo, file.io, uguu, tmpfiles, gofile, imgpile, dropbox, google drive, onedrive, azure blob, github, immich, ftp, sftp, webdav, s3-compatible storage (aws, cloudflare r2, backblaze b2), and custom http endpoints." },
  { q: "where are screenshots saved?", a: "by default in your pictures/oddsnap folder. you can change this in settings along with the file format and naming pattern." },
  { q: "what recording formats are supported?", a: "gif, mp4, webm, and mkv. you can record with microphone audio, desktop audio, or both. frame rate and quality are configurable." },
  { q: "what translation services are supported?", a: "oddsnap supports argos translate and an open-source local model after their optional runtimes are installed, plus google translate for online translation. available language pairs depend on the selected provider and installed models." },
  { q: "how is oddsnap different from sharex?", a: "oddsnap has a modern, clean interface with built-in sticker creation, ai redirects, and a searchable history that reads the text in your screenshots. it focuses on being simple to use while still being powerful." },
  { q: "can i customize hotkeys?", a: "yes. capture and utility actions have configurable global hotkeys. you can set hotkeys for screenshots, ocr, the color picker, recording, stickers, and more in settings." },
  { q: "does oddsnap have a portable version?", a: "yes. the downloads page includes both a windows installer (recommended) and a portable zip." },
  { q: "how do i update oddsnap?", a: "installed builds can update through the app. you can also download the latest installer or portable build directly from the downloads page." },
  { q: "does oddsnap support multiple monitors?", a: "yes. screenshot selection can span the Windows virtual desktop or be limited to the current monitor, and recording and color-picking tools use monitor-aware coordinates." },
];

function detectArch(): "arm64" | "x64" {
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("arm64") || ua.includes("aarch64")) return "arm64";
  return "x64";
}

function pickInstaller(release: { assets: { name: string; browser_download_url: string }[] }, arch: "arm64" | "x64") {
  const exes = release.assets.filter((a) => a.name.toLowerCase().endsWith(".exe"));
  const match = exes.find((a) => a.name.toLowerCase().includes(arch));
  const installer = exes.find((a) => a.name.toLowerCase().includes("setup"));
  return (match ?? installer ?? exes[0])?.browser_download_url ?? null;
}

function WindowsIcon({ size = 14 }: { size?: number }) {
  return (
    <svg viewBox="0 0 88 88" width={size} height={size} fill="currentColor" aria-hidden="true">
      <path d="m0 12.402 35.687-4.86.016 34.423-35.67.203zm35.67 33.529.028 34.453L.028 75.48.026 45.7zm4.326-39.025L87.314 0v41.527l-47.318.376zm47.329 39.349-.011 41.34-47.318-6.678-.066-34.739z" />
    </svg>
  );
}

export default function Home() {
  const base = import.meta.env.BASE_URL;
  const assetBase = base + "assets/site/";
  const { releases } = useReleases();
  const [downloadUrl, setDownloadUrl] = useState<string | null>(null);

  useEffect(() => {
    if (releases.length === 0) return;
    setDownloadUrl(pickInstaller(releases[0], detectArch()));
  }, [releases]);

  return (
    <div>
      <section className="relative left-1/2 w-screen -translate-x-1/2">
        <HeroCapture>
          <div className="absolute inset-x-0 top-[150px] flex flex-col items-center text-center">
            <h1 className="w-[820px]">
              <img
                src={assetBase + "oddsnap.png"}
                alt="OddSnap"
                width={1250}
                height={232}
                className="w-full"
                style={{ filter: "brightness(0) invert(1) drop-shadow(6px 6px 0 #081536)" }}
              />
            </h1>
            <p className="font-pixel mt-[34px] text-[44px] text-white [text-shadow:4px_4px_0_#081536]">
              a free screenshot tool for windows
            </p>
            <a
              href={downloadUrl ?? base + "#/downloads"}
              className="pixel-btn mt-[36px] h-[84px] gap-[16px] bg-white px-[40px] text-[34px] text-[#0D0D0D] [border-width:4px] [box-shadow:8px_8px_0_#081536]"
            >
              <WindowsIcon size={30} />
              download
            </a>
            <p className="mt-[28px] text-[26px] text-white [text-shadow:3px_3px_0_#081536]">
              or <code className="select-all normal-case">winget install JasperDevs.OddSnap</code>
            </p>
          </div>
        </HeroCapture>
      </section>

      <div className="mx-auto max-w-[960px] pt-6">

        {showcase.map((s, i) => (
          <section key={s.title} className={`grid items-center gap-8 py-12 md:grid-cols-2 md:gap-14 ${i ? "border-t-2 border-[#0D0D0D]" : ""}`}>
            <div className={i % 2 ? "md:order-2" : ""}>
              <h2 className="font-pixel text-[30px] leading-tight">{s.title}</h2>
              <p className="mt-3 max-w-[26rem] text-[16px] leading-relaxed text-[#0D0D0D]/70">{s.desc}</p>
            </div>
            <img
              src={assetBase + s.img}
              alt={s.alt}
              width={s.w}
              height={s.h}
              loading="lazy"
              decoding="async"
              className="w-full border-2 border-[#0D0D0D]"
            />
          </section>
        ))}

        <section className="border-t-2 border-[#0D0D0D] py-12">
          <h2 className="font-pixel text-[30px] leading-tight">and also</h2>
          <p className="mt-3 max-w-[44rem] text-[16px] leading-relaxed text-[#0D0D0D]/70">
            {features.join(", ")}.
          </p>
        </section>

        <section className="border-t-2 border-[#0D0D0D] py-12">
          <h2 className="font-pixel text-[30px] leading-tight">privacy</h2>
          <p className="mt-3 max-w-[44rem] text-[16px] leading-relaxed text-[#0D0D0D]/70">
            no account and no telemetry. capture and local processing run on your machine. your captures stay on your computer unless you choose an upload, cloud processing, or a third-party redirect. oddsnap checks github for updates, which you can turn off.
          </p>
        </section>

        <section className="border-t-2 border-[#0D0D0D] py-12">
          <h2 className="font-pixel text-[30px] leading-tight">questions</h2>
          <div className="mt-4">
            {faq.map((item) => (
              <details key={item.q} className="group border-b border-[#0D0D0D]/20 py-3">
                <summary className="flex list-none items-center justify-between gap-4 text-[16px] [&::-webkit-details-marker]:hidden">
                  {item.q}
                  <span className="font-pixel text-[20px] leading-none group-open:hidden" aria-hidden="true">+</span>
                  <span className="font-pixel hidden text-[20px] leading-none group-open:inline" aria-hidden="true">-</span>
                </summary>
                <p className="mt-2 max-w-[44rem] text-[15px] leading-relaxed text-[#0D0D0D]/70">{item.a}</p>
              </details>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
