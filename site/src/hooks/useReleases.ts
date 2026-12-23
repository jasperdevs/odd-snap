import { useState, useEffect } from "react";
import numbers from "../data/numbers.json";

export interface ReleaseAsset {
  name: string;
  browser_download_url: string;
  size: number;
  /** Only from GitHub itself. */
  download_count?: number;
}

export interface Release {
  id: number;
  tag_name: string;
  published_at: string;
  body: string;
  html_url: string;
  assets: ReleaseAsset[];
}

/** The releases on GitHub. It answers each visitor only so often per hour: then these are the ones saved with the website. */
export function useReleases() {
  const [releases, setReleases] = useState<Release[]>([]);

  useEffect(() => {
    fetch("https://api.github.com/repos/jasperdevs/odd-snap/releases?per_page=20", { signal: AbortSignal.timeout(4000) })
      .then((res) => res.json())
      .then((data) => (Array.isArray(data) && data.length ? data : Promise.reject()))
      .catch(async () => (await import("../data/releases.json")).default)
      .then(setReleases);
  }, []);

  return releases;
}

/** How often an installer or portable version was downloaded: the saved number, and what the newest releases gained since. */
export function downloadsOf(releases: Release[]) {
  const saved: Record<string, number | undefined> = numbers.newest;
  return releases.reduce((total, { tag_name, assets }) => {
    const now = assets.reduce((sum, { name, download_count = 0 }) => sum + (/\.(exe|zip)$/i.test(name) ? download_count : 0), 0);
    return total + Math.max(0, now - (saved[tag_name] ?? 0));
  }, numbers.downloads);
}
