import type { Release, ReleaseAsset } from "../hooks/useReleases";
import { DownloadIcon, systemIcons } from "./Icons";
import { here, isForThisProcessor, isPortable, isProgram, kindOf, systemOf, systems, type System } from "../data/systems";
import { language, t, type Key } from "../i18n";

const store = "https://apps.microsoft.com/detail/9n2jbw0twhp4";

/** What to know before downloading for a system. */
const hints: Record<System, Key[]> = { Windows: ["dl.windows", "dl.dotnet"], Mac: ["dl.mac"], Linux: ["dl.linux"] };

function label(name: string) {
  const kind = kindOf(name);
  if (/setup/i.test(name)) return t("dl.installer", { windows: kind });
  return /portable/i.test(name) ? t("dl.portable", { windows: kind }) : kind;
}

const megabytes = (bytes: number) => `${(bytes / 1e6).toLocaleString(language, { maximumFractionDigits: 1 })} MB`;

function Downloads({ assets }: { assets: ReleaseAsset[] }) {
  const isMine = ({ name }: ReleaseAsset) => systemOf(name) === here && isForThisProcessor(name);
  return [...assets].sort((a, b) => Number(isMine(b)) - Number(isMine(a))).map((asset) => (
    <li key={asset.name}>
      <span>
        {label(asset.name)} <small dir="ltr">{megabytes(asset.size)}</small> {isMine(asset) && here !== "Mac" && <small>{t("dl.recommended")}</small>}
      </span>
      <a href={asset.browser_download_url} className={`button ${isMine(asset) && isProgram(asset) ? "primary" : ""}`} aria-label={`${t("home.download")}: ${label(asset.name)}`}>
        <DownloadIcon />{t("home.download")}
      </a>
    </li>
  ));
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
      {systems.map((system) => {
        const programs = release.assets.filter((asset) => isProgram(asset) && systemOf(asset.name) === system);
        return programs.length > 0 && (
          <section key={system}>
            <h3>{systemIcons[system]}{system}</h3>
            {latest && <p className="quiet">{hints[system].map((key) => t(key)).join(" ")}</p>}
            <ul className="downloads">
              <Downloads assets={programs} />
              {latest && system === "Windows" && (
                <li>
                  <span>{t("dl.store")}</span>
                  <a href={store} target="_blank" rel="noopener noreferrer" className="button">Microsoft Store</a>
                </li>
              )}
            </ul>
          </section>
        );
      })}
      <details>
        <summary>{t("dl.extras")}</summary>
        <ul className="downloads">
          <Downloads assets={release.assets.filter(isPortable)} />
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
