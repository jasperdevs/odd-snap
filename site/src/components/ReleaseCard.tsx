import type { Release, ReleaseAsset } from "../hooks/useReleases";
import { DownloadIcon } from "./Icons";
import { language, t } from "../i18n";

type Arch = "x64" | "arm64" | "x86" | "unknown";

const thisPc: Arch = /arm64|aarch64/i.test(navigator.userAgent) ? "arm64" : "x64";

function archOf(name: string): Arch {
  if (/arm64|aarch64/i.test(name)) return "arm64";
  if (/x64|x86_64|amd64/i.test(name)) return "x64";
  return /x86/i.test(name) ? "x86" : "unknown";
}

const isProgram = (asset: ReleaseAsset) => /\.exe$/i.test(asset.name);
const isZip = (asset: ReleaseAsset) => /\.zip$/i.test(asset.name);
export const isForWindows = (asset: ReleaseAsset) => isProgram(asset) || isZip(asset);

function label(name: string) {
  const arch = archOf(name);
  const windows = arch === "unknown" ? "Windows" : `Windows (${arch === "arm64" ? "Arm64" : arch})`;
  if (/setup/i.test(name)) return t("dl.installer", { windows });
  return /portable/i.test(name) ? t("dl.portable", { windows }) : windows;
}

const megabytes = (bytes: number) => `${(bytes / 1e6).toLocaleString(language, { maximumFractionDigits: 1 })} MB`;

function Downloads({ assets }: { assets: ReleaseAsset[] }) {
  const mineFirst = [...assets].sort((a, b) => Number(archOf(b.name) === thisPc) - Number(archOf(a.name) === thisPc));
  return mineFirst.map((asset) => {
    const mine = archOf(asset.name) === thisPc;
    return (
      <li key={asset.name}>
        <span>
          {label(asset.name)} <small dir="ltr">{megabytes(asset.size)}</small> {mine && <small>{t("dl.recommended")}</small>}
        </span>
        <a href={asset.browser_download_url} className={`button ${mine && isProgram(asset) ? "primary" : ""}`} aria-label={`${t("home.download")}: ${label(asset.name)}`}>
          <DownloadIcon />{t("home.download")}
        </a>
      </li>
    );
  });
}

const escapeHtml = (text: string) =>
  text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#039;");

/** The few kinds of formatting the release notes use. */
function toHtml(notes: string) {
  return escapeHtml(notes)
    .replace(/^#{1,3} (.+)$/gm, "<h3>$1</h3>")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/^[*-] (.+)$/gm, "<li>$1</li>")
    .replace(/(<li>.*<\/li>\r?\n?)+/g, (items) => `<ul>${items}</ul>`)
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>')
    .split("\n")
    .map((line) => (!line.trim() || /^<\/?(h3|ul|li)/.test(line.trim()) ? line : `<p>${line.trim()}</p>`))
    .join("\n");
}

// Release notes also list the downloads this page already shows: before the changes, and in newer ones after them too.
const changesOnly = (notes: string) => notes
  .replace(/^[\s\S]*?^## What's new\r?\n/m, "").replace(/^## Other downloads\r?\n[\s\S]*/m, "")
  .replace(/^## Downloads\r?\n[\s\S]*?(?=^## )/m, "").replace(/^## Changes\r?\n/m, "").trim();

export default function ReleaseCard({ release, latest }: { release: Release; latest: boolean }) {
  const changes = changesOnly(release.body ?? "");
  const date = new Date(release.published_at).toLocaleDateString(language, { year: "numeric", month: "long", day: "numeric" });

  return (
    <article className="release">
      <h2>
        <span dir="ltr">{release.tag_name}</span> {latest && <small className="tag">{t("dl.latest")}</small>} <small>{date}</small>
      </h2>
      <ul className="downloads"><Downloads assets={release.assets.filter(isProgram)} /></ul>
      {latest && <p className="quiet">{t("dl.dotnet")}</p>}
      <details>
        <summary>{t("dl.extras")}</summary>
        <ul className="downloads">
          <Downloads assets={release.assets.filter(isZip)} />
          <li>
            <span>{t("dl.source")}</span>
            <a href={release.html_url} target="_blank" rel="noopener noreferrer" className="button">{t("dl.viewGithub")}</a>
          </li>
        </ul>
      </details>
      {changes && (
        <details>
          <summary>{t("dl.changed")}</summary>
          <div className="notes" lang="en" dir="ltr" dangerouslySetInnerHTML={{ __html: toHtml(changes) }} />
        </details>
      )}
    </article>
  );
}
