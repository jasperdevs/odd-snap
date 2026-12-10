import { useEffect, useState } from "react";
import { useReleases } from "../hooks/useReleases";
import Comparison from "../components/Comparison";
import FeatureSlides from "../components/FeatureSlides";
import HeroCapture from "../components/HeroCapture";
import HeroLogo from "../components/HeroLogo";
import { GitHubIcon, Pixels, WindowsIcon } from "../components/PixelIcons";
import { t } from "../i18n";

const arrow = [
  "...xxxx",
  "..x....",
  ".x.....",
  ".x.....",
  "xxx....",
  ".x.....",
];

const facts = [1, 2, 3, 4, 5, 6] as const;
const faq = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14] as const;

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
        {t("home.download")}
      </a>
      <a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer" className="pixel-btn bg-white">
        <GitHubIcon />
        github
      </a>
    </div>
  );
}

export default function Home() {
  const { releases } = useReleases();
  const [downloadUrl, setDownloadUrl] = useState<string | null>(null);

  useEffect(() => {
    if (releases.length === 0) return;
    setDownloadUrl(pickInstaller(releases[0], detectArch()));
  }, [releases]);

  return (
    <div>
      <section className="relative ms-[calc(50%-50vw)] w-screen" data-sky>
        <HeroCapture>
          <div className="flex flex-col items-center px-6 pb-8 pt-10 text-center text-white">
            <HeroLogo />
            <p className="font-pixel mt-4 text-[18px] [text-shadow:2px_2px_0_#081536] sm:text-[24px]">{t("home.tagline")}</p>
            <GetButtons href={downloadUrl ?? "#/downloads"} />
            <p className="mt-6 bg-[#081536] px-3 py-1.5 text-[14px]">
              {t("home.or")}{" "}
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
            <span>{t("home.almost")}</span>
          </span>{" "}
          {t("home.everything")}
        </h2>
        <FeatureSlides />
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">{t("home.good")}</h2>
        <dl className="mt-6 grid gap-x-10 gap-y-6 sm:grid-cols-2 lg:grid-cols-3">
          {facts.map((n) => (
            <div key={n}>
              <dt className="font-pixel text-[20px]">{t(`fact.${n}.t`)}</dt>
              <dd className="mt-1 text-[16px] leading-relaxed text-[#0D0D0D]/75">{t(`fact.${n}.d`)}</dd>
            </div>
          ))}
        </dl>
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">{t("home.compare")}</h2>
        <Comparison />
        <p className="mt-6 text-[15px] leading-relaxed text-[#0D0D0D]/70">
          {t("home.compareNote")}
        </p>
      </section>

      <section className="border-t-2 border-[#0D0D0D] py-14">
        <h2 className="section-title">{t("home.questions")}</h2>
        <div className="mt-4">
          {faq.map((n) => (
            <details key={n} className="group border-b border-[#0D0D0D]/20 py-3">
              <summary className="flex list-none items-center justify-between gap-4 text-[16px] [&::-webkit-details-marker]:hidden">
                {t(`q.${n}.q`)}
                <span className="font-pixel text-[20px] leading-none group-open:hidden" aria-hidden="true">+</span>
                <span className="font-pixel hidden text-[20px] leading-none group-open:inline" aria-hidden="true">-</span>
              </summary>
              <p className="mt-2 max-w-[44rem] text-[15px] leading-relaxed text-[#0D0D0D]/70">{t(`q.${n}.a`)}</p>
            </details>
          ))}
        </div>
      </section>

      <section className="border-t-2 border-[#0D0D0D] pt-14 text-center">
        <h2 className="section-title">{t("home.first")}</h2>
        <GetButtons href={downloadUrl ?? "#/downloads"} />
      </section>
    </div>
  );
}
