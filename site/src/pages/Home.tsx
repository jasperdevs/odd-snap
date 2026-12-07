import { useEffect, useState } from "react";
import { useReleases } from "../hooks/useReleases";
import FeatureSlides from "../components/FeatureSlides";
import GitHubIcon from "../components/GitHubIcon";
import HeroCapture from "../components/HeroCapture";
import PrivateDemo from "../components/PrivateDemo";

const facts = [
  ["free", "no ads, no paid version, and the source code is public."],
  ["no account", "install it and press a shortcut. nothing to sign up for."],
  ["stays on your pc", "your captures go nowhere unless you upload or send them."],
  ["fits windows 11", "dark and light, your accent color, and contrast themes."],
  ["40 languages", "it follows the language of your windows."],
  ["portable too", "run it from a folder, without installing."],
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

function GetButtons({ href }: { href: string }) {
  return (
    <div className="mt-6 flex flex-wrap items-center justify-center gap-4 text-[#0D0D0D]">
      <a href={href} className="pixel-btn bg-white">
        <WindowsIcon size={16} />
        download
      </a>
      <a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer" className="pixel-btn bg-white">
        <GitHubIcon size={18} />
        github
      </a>
    </div>
  );
}

export default function Home() {
  const base = import.meta.env.BASE_URL;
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
          <div className="flex flex-col items-center px-6 py-8 text-center text-white">
            <h1>
              <img
                src={base + "assets/site/oddsnap.png"}
                alt="OddSnap"
                width={1250}
                height={232}
                className="w-[300px] sm:w-[440px]"
                style={{ filter: "brightness(0) invert(1) drop-shadow(4px 4px 0 #081536)" }}
              />
            </h1>
            <p className="font-pixel mt-4 text-[18px] [text-shadow:2px_2px_0_#081536] sm:text-[24px]">a free screenshot tool for windows</p>
            <GetButtons href={downloadUrl ?? base + "#/downloads"} />
            <p className="mt-5 text-[15px] [text-shadow:1px_1px_0_#081536]">
              or <code className="select-all">winget install JasperDevs.OddSnap</code>
            </p>
          </div>
        </HeroCapture>
      </section>

      <section className="py-14">
        <PrivateDemo />
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">everything it does</h2>
        <FeatureSlides />
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">good to know</h2>
        <dl className="mt-6 grid gap-x-10 gap-y-6 sm:grid-cols-2 lg:grid-cols-3">
          {facts.map(([title, text]) => (
            <div key={title}>
              <dt className="font-pixel text-[20px]">{title}</dt>
              <dd className="mt-1 text-[16px] leading-relaxed text-[#0D0D0D]/75">{text}</dd>
            </div>
          ))}
        </dl>
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">how it compares</h2>
        <div className="mt-6 overflow-x-auto" tabIndex={0} role="region" aria-label="comparison table">
          <table className="w-full min-w-[600px] border-collapse text-left text-[16px]">
            <thead>
              <tr className="border-b-2 border-[#0D0D0D]">
                <td />
                {["oddsnap", "snipping tool", "sharex"].map((name) => (
                  <th key={name} scope="col" className="font-pixel px-4 py-3 text-[18px] font-normal">{name}</th>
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
        <p className="mt-4 max-w-[46rem] text-[15px] leading-relaxed text-[#0D0D0D]/70">
          all three are good. snipping tool is already on your pc, and sharex has many more options. checked in december 2026.
        </p>
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">questions</h2>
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

      <section className="border-t-2 border-[#0D0D0D] pt-14 text-center">
        <h2 className="section-title">take your first screenshot</h2>
        <GetButtons href={downloadUrl ?? base + "#/downloads"} />
      </section>
    </div>
  );
}
