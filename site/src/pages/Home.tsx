import { useEffect, useState } from "react";
import { useReleases } from "../hooks/useReleases";
import Comparison from "../components/Comparison";
import FeatureSlides from "../components/FeatureSlides";
import HeroCapture from "../components/HeroCapture";
import HeroLogo from "../components/HeroLogo";
import { GitHubIcon, Pixels, WindowsIcon } from "../components/PixelIcons";

const arrow = [
  "...xxxx",
  "..x....",
  ".x.....",
  ".x.....",
  "xxx....",
  ".x.....",
];

const facts = [
  ["free", "no ads, no paid version, and the source code is public."],
  ["modern windows 11 design", "it fits right in: dark and light, your accent color, and contrast themes."],
  ["stays on your pc", "your captures go nowhere unless you upload or send them."],
  ["no account", "install it and press a shortcut. nothing to sign up for."],
  ["40 languages", "it follows the language of your windows."],
  ["portable too", "run it from a folder, without installing."],
];

const faq = [
  { q: "what windows versions are supported?", a: "windows 10 (version 2004 or newer) and windows 11, on x64, arm64, and x86." },
  { q: "does oddsnap work offline?", a: "core capture, annotation, windows ocr, color picking, and gif recording work offline. video recording needs ffmpeg, which oddsnap can install for you. uploads, cloud processing, google translate, opening ai tools, updates, and optional model installation use the internet." },
  { q: "can i change the shortcuts?", a: "yes. every tool can have its own, in settings under tools." },
  { q: "where are screenshots saved?", a: "by default in your pictures/oddsnap folder. you can change this in settings along with the naming pattern and the file format: png, jpeg, bmp, or webp. any screenshot can also be saved as a pdf whose text you can search." },
  { q: "how does hiding private info work?", a: "turn it on in capture settings and type the words to hide, separated by commas. use * for any characters, like *@gmail.com. it can also find email addresses, phone, card and bank numbers, passwords, and keys by itself, but not names or street addresses. oddsnap reads each screenshot on your pc and paints over every match before it is copied, saved, or uploaded. very small text can be missed, so check before you share. it works on screenshots, not on recordings." },
  { q: "can i start it from a script or a stream deck?", a: "yes. everything with a shortcut also has a command, like oddsnap.exe fullscreen, window, text, or record. if oddsnap is not running yet, it starts first. the full list is in the readme on github." },
  { q: "do stickers need anything installed?", a: "no. pick a model in settings under stickers and oddsnap downloads it and runs it on your pc. only the option for nvidia graphics cards installs python." },
  { q: "how does ocr work?", a: "oddsnap uses the windows built-in ocr engine. no downloads or setup needed. it supports all languages installed in your windows language settings." },
  { q: "what translation services are supported?", a: "two that run on your pc, which oddsnap downloads when you ask for them (argos translate and an open-source model), and google translate online." },
  { q: "what recording formats are supported?", a: "gif, mp4, webm, and mkv. you can record with microphone audio, desktop audio, and your webcam, and pause at any time. when you are done you can cut parts out, change the speed, and add captions. frame rate and quality are configurable." },
  { q: "can i upload screenshots automatically?", a: "yes. oddsnap supports auto-upload to 21 destinations: imgur, imgbb, catbox, litterbox, gyazo, file.io, uguu, tmpfiles, gofile, imgpile, dropbox, google drive, onedrive, azure blob, github, immich, ftp, sftp, webdav, s3-compatible storage (aws, cloudflare r2, backblaze b2), and custom http endpoints." },
  { q: "does oddsnap support multiple monitors?", a: "yes. drag across all of them at once, or keep the selection on the monitor you are on." },
  { q: "how do i update oddsnap?", a: "the installed version tells you when there is an update and installs it for you. for the portable one, download the new zip." },
  { q: "how is oddsnap different from sharex?", a: "sharex does more overall and is great for power users. oddsnap is for people who want something simpler that looks at home on windows 11. it also blacks out the words you choose by itself, and finds old screenshots by the text inside them." },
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

function GetButtons({ href }: { href: string }) {
  return (
    <div className="mt-6 flex flex-wrap items-center justify-center gap-4 text-[#0D0D0D]">
      <a href={href} className="pixel-btn bg-white">
        <WindowsIcon />
        download
      </a>
      <a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer" className="pixel-btn bg-white">
        <GitHubIcon />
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
      <section className="relative left-1/2 w-screen -translate-x-1/2" data-sky>
        <HeroCapture>
          <div className="flex flex-col items-center px-6 pb-8 pt-10 text-center text-white">
            <HeroLogo />
            <p className="font-pixel mt-4 text-[18px] [text-shadow:2px_2px_0_#081536] sm:text-[24px]">a free screenshot tool for windows</p>
            <GetButtons href={downloadUrl ?? base + "#/downloads"} />
            <p className="mt-6 bg-[#081536] px-3 py-1.5 text-[14px]">
              or{" "}
              <code className="ml-1 select-all">winget install JasperDevs.OddSnap</code>
            </p>
          </div>
        </HeroCapture>
      </section>

      <section className="pb-14 pt-20">
        <h2 className="section-title relative">
          {/* Corrected with a red pen, like you would in the app. */}
          <span className="almost">
            <Pixels rows={arrow} size={28} />
            <span>*almost*</span>
          </span>{" "}
          everything it does
        </h2>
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
        <h2 className="section-title">how it compares*</h2>
        <Comparison />
        <p className="mt-6 text-[15px] leading-relaxed text-[#0D0D0D]/70">
          * things may have changed since we last checked, in december 2026.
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
