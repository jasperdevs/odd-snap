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
  "webcam in recordings",
  "follows windows contrast themes",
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

type Shot = { src: string; alt: string; w: number; h: number; label?: string };

const privateShots: Shot[] = [
  { src: "private-before.webp", alt: "An account page with a name, email, phone number, address and key", w: 1200, h: 900, label: "before" },
  { src: "private-after.webp", alt: "The same page with all of those blacked out", w: 1200, h: 900, label: "after" },
];

const showcase: { title: string; desc: string; shots: Shot[] }[] = [
  { title: "annotate", desc: "arrows, text, shapes, blur, highlights, freehand, step numbers, emoji, and ruler with undo/redo.", shots: [{ src: "promo.png", alt: "Drawing on the screen with the capture toolbar open", w: 1920, h: 1080 }] },
  { title: "scrolling capture", desc: "select an area and scroll. everything you scroll past is joined into one very long screenshot.", shots: [{ src: "scrolling.webp", alt: "A page being captured while it scrolls, next to the finished screenshot of the whole page", w: 1600, h: 1960 }] },
  { title: "smart search", desc: "type any words from a screenshot and find it again, even with typos. searches file names and the text inside your pictures.", shots: [{ src: "search.webp", alt: "Capture history searched for tirp, showing every trip screenshot", w: 1600, h: 1191 }] },
  { title: "record", desc: "save as gif, mp4, webm, or mkv, and pause whenever you like. add your microphone, desktop audio, and webcam. gif works right away, and ffmpeg for the video formats installs in one click.", shots: [{ src: "recording.webp", alt: "A recording with pause, stop and discard buttons and a camera picture in the corner", w: 960, h: 640 }] },
  { title: "cut out", desc: "drag over a part you don't need. it's removed, and the rest closes up.", shots: [{ src: "cut-before.webp", alt: "A band of an order summary marked for removal", w: 1200, h: 900, label: "drag over it" }, { src: "cut-after.webp", alt: "The order summary without that part", w: 1200, h: 478, label: "it's gone" }] },
  { title: "text & colors", desc: "any installed font, with outline, shadow, and background. pick any color and save the ones you like.", shots: [{ src: "text.webp", alt: "Text on the screen with its formatting bar", w: 1200, h: 800 }] },
  { title: "ocr & translate", desc: "copy text out of anything on your screen. translate it locally with argos or online with google.", shots: [{ src: "ocr.webp", alt: "The text capture window with recognized text and its French translation", w: 1560, h: 1120 }] },
  { title: "stickers", desc: "remove backgrounds on your own pc with 4 ai models. add an outline and shadow, and save as a transparent png.", shots: [{ src: "stickers.webp", alt: "A photo of a dog, and a preview of the same dog cut out as a sticker", w: 1600, h: 1067 }] },
  { title: "color picker", desc: "pick any color on screen with a magnified preview. the hex value goes to your clipboard.", shots: [{ src: "color-picker.webp", alt: "A magnifier showing the color under the pointer", w: 1200, h: 800 }] },
  { title: "open in chatgpt, claude, gemini, or google lens", desc: "choose open in from any capture's menu. the image is copied and ready to paste. google lens needs a link, so that one uploads it first.", shots: [{ src: "open-in.webp", alt: "A capture's menu with the list of AI tools open", w: 1600, h: 1100 }] },
  { title: "recent captures", desc: "a small window with your latest captures, ready to copy again.", shots: [{ src: "recent.webp", alt: "The recent captures window", w: 1600, h: 1100 }] },
  { title: "uploads", desc: "21 destinations, with the popular ones up front: imgur, dropbox, google drive, onedrive, s3, github, immich, webdav, and more.", shots: [{ src: "uploads.webp", alt: "The list of upload services", w: 1600, h: 1191 }] },
];

// checked december 2026 against each project's own pages
const comparison: [string, string, string, string][] = [
  ["hides words you choose, by itself", "yes", "emails and phone numbers, when you click it", "by hand, in the editor"],
  ["finds screenshots by the text in them", "yes, even with typos", "not built in", "by file name, window, or app"],
  ["scrolling capture", "yes", "not built in", "yes"],
  ["copy text from the screen", "yes", "yes", "yes"],
  ["recording", "gif and video", "video, and short gifs on newer versions", "gif and video"],
  ["removes backgrounds", "yes", "not built in", "yes"],
  ["uploads for you", "21 services", "through the share menu", "many services"],
  ["open source", "yes", "no", "yes"],
];

const faq = [
  { q: "what is oddsnap?", a: "oddsnap is a free, open-source screenshot and screen recording tool for windows. it replaces tools like sharex with a clean, modern interface." },
  { q: "is oddsnap free?", a: "yes, completely free and open source under the gpl-3.0 license. no ads, no tracking, no premium tiers." },
  { q: "does oddsnap work offline?", a: "core capture, annotation, windows ocr, color picking, and gif recording work offline. video recording needs ffmpeg, which oddsnap can install for you. uploads, cloud processing, google translate, opening ai tools, updates, and optional model installation use the internet." },
  { q: "what windows versions are supported?", a: "windows 10 (version 2004 or newer) and windows 11, on x64, arm64, and x86." },
  { q: "how does ocr work?", a: "oddsnap uses the windows built-in ocr engine. no downloads or setup needed. it supports all languages installed in your windows language settings." },
  { q: "how does hiding private info work?", a: "turn it on in capture settings and type the words to hide, separated by commas. use * for any characters, like *@gmail.com. oddsnap reads each screenshot on your pc and paints over every match before it is copied, saved, or uploaded. very small text can be missed, so check before you share. it works on screenshots, not on recordings." },
  { q: "can i upload screenshots automatically?", a: "yes. oddsnap supports auto-upload to 21 destinations: imgur, imgbb, catbox, litterbox, gyazo, file.io, uguu, tmpfiles, gofile, imgpile, dropbox, google drive, onedrive, azure blob, github, immich, ftp, sftp, webdav, s3-compatible storage (aws, cloudflare r2, backblaze b2), and custom http endpoints." },
  { q: "where are screenshots saved?", a: "by default in your pictures/oddsnap folder. you can change this in settings along with the file format and naming pattern." },
  { q: "what recording formats are supported?", a: "gif, mp4, webm, and mkv. you can record with microphone audio, desktop audio, and your webcam, and pause at any time. frame rate and quality are configurable." },
  { q: "what translation services are supported?", a: "oddsnap supports argos translate and an open-source local model after their optional runtimes are installed, plus google translate for online translation. available language pairs depend on the selected provider and installed models." },
  { q: "how is oddsnap different from sharex?", a: "sharex does more overall and is great for power users. oddsnap is for people who want something simpler that looks at home on windows 11. it also blacks out the words you choose by itself, and finds old screenshots by the text inside them." },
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

function Figure({ shot, base }: { shot: Shot; base: string }) {
  return (
    <figure>
      <img
        src={base + shot.src}
        alt={shot.alt}
        width={shot.w}
        height={shot.h}
        loading="lazy"
        decoding="async"
        className="h-auto w-full border-2 border-[#0D0D0D]"
      />
      {shot.label && <figcaption className="font-pixel mt-2 text-center text-[18px]">{shot.label}</figcaption>}
    </figure>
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

      <div className="relative left-1/2 w-[min(1320px,calc(100vw-48px))] -translate-x-1/2 pt-6">
        <section className="py-12 text-center">
          <h2 className="font-pixel text-[34px] leading-tight sm:text-[46px]">hides your private info</h2>
          <p className="mx-auto mt-4 max-w-[46rem] text-[18px] leading-relaxed text-[#0D0D0D]/70">
            type the words you never want to show. oddsnap finds them in every screenshot and blacks them out before it's copied, saved, or uploaded. it all happens on your pc. very small text can be missed, so take a quick look before you share.
          </p>
          <p className="mx-auto mt-6 w-fit max-w-full border-2 border-[#0D0D0D] px-4 py-2 text-left text-[16px]">
            <span className="text-[#0D0D0D]/60">words to hide: </span>jane doe, *@example.com, 555-0134, maple street, sk-*
          </p>
          <div className="mt-8 grid gap-6 md:grid-cols-2">
            {privateShots.map((shot) => (
              <Figure key={shot.src} shot={shot} base={assetBase} />
            ))}
          </div>
        </section>

        {showcase.map((s) => (
          <section key={s.title} className="grid items-center gap-6 border-t-2 border-[#0D0D0D] py-14 md:grid-cols-[minmax(0,1fr)_minmax(0,2.4fr)] md:gap-12">
            <div>
              <h2 className="font-pixel text-[30px] leading-tight">{s.title}</h2>
              <p className="mt-3 max-w-[30rem] text-[17px] leading-relaxed text-[#0D0D0D]/70">{s.desc}</p>
            </div>
            <div className="grid gap-6">
              {s.shots.map((shot) => (
                <Figure key={shot.src} shot={shot} base={assetBase} />
              ))}
            </div>
          </section>
        ))}

        <section className="border-t-2 border-[#0D0D0D] py-14">
          <h2 className="font-pixel text-[30px] leading-tight">how it compares</h2>
          <div className="mt-6 overflow-x-auto" tabIndex={0} role="region" aria-label="comparison table">
            <table className="w-full min-w-[720px] border-collapse text-left text-[16px]">
              <thead>
                <tr className="border-b-2 border-[#0D0D0D]">
                  <td />
                  {["oddsnap", "snipping tool", "sharex"].map((name) => (
                    <th key={name} scope="col" className="font-pixel px-4 py-3 text-[19px] font-normal">{name}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {comparison.map(([feature, ...values]) => (
                  <tr key={feature} className="border-b border-[#0D0D0D]/20 align-top">
                    <th scope="row" className="py-3 pr-4 font-normal">{feature}</th>
                    {values.map((value, i) => (
                      <td key={i} className={`px-4 py-3 ${i ? "text-[#0D0D0D]/70" : "bg-[#0D0D0D]/5"}`}>{value}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="mt-4 max-w-[46rem] text-[15px] leading-relaxed text-[#0D0D0D]/60">
            all three are good. snipping tool is already on your pc, and sharex has many more options. checked in december 2026.
          </p>
        </section>

        <section className="border-t-2 border-[#0D0D0D] py-12">
          <h2 className="font-pixel text-[30px] leading-tight">and also</h2>
          <p className="mt-3 max-w-[44rem] text-[16px] leading-relaxed text-[#0D0D0D]/70">
            {features.join(", ")}.
          </p>
        </section>

        <section className="border-t-2 border-[#0D0D0D] py-12">
          <h2 className="font-pixel text-[30px] leading-tight">privacy</h2>
          <p className="mt-3 max-w-[44rem] text-[16px] leading-relaxed text-[#0D0D0D]/70">
            no account and no telemetry. capture and local processing run on your machine. your captures stay on your computer unless you choose an upload, cloud processing, or open one in an ai tool. oddsnap checks github for updates, which you can turn off.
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
