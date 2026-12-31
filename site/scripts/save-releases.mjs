// Keeps a copy of the newest releases and of the numbers with the website, for when GitHub does not answer a visitor.
import { writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const data = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../src/data");
const token = process.env.GITHUB_TOKEN;
const isDownload = ({ name }) => /\.(exe|zip|dmg|AppImage)$/i.test(name); // the rest are files for updates

async function ask(what) {
  const answer = await fetch(`https://api.github.com/repos/jasperdevs/odd-snap${what}`, {
    headers: token ? { authorization: `Bearer ${token}` } : {}, signal: AbortSignal.timeout(20000),
  });
  if (!answer.ok) throw new Error(`GitHub said ${answer.status}`);
  return answer.json();
}

try {
  const { stargazers_count: stars } = await ask("");
  const all = [];
  for (let page = 1, more = true; more; page++) {
    const some = await ask(`/releases?per_page=100&page=${page}`);
    all.push(...some.filter((release) => !release.draft));
    more = some.length === 100;
  }
  const count = (release) => release.assets.filter(isDownload).reduce((sum, asset) => sum + asset.download_count, 0);
  const downloads = all.reduce((sum, release) => sum + count(release), 0);
  // A visitor's browser asks for the newest 20 only, and adds what they gained since.
  const newest = Object.fromEntries(all.slice(0, 20).map((release) => [release.tag_name, count(release)]));
  await writeFile(path.join(data, "numbers.json"), `${JSON.stringify({ stars, downloads, newest }, null, 1)}\n`);

  const releases = all.filter((release) => !release.prerelease).slice(0, 6).map(({ id, tag_name, published_at, body, html_url, assets }) => ({
    id, tag_name, published_at, body, html_url,
    assets: assets.filter(isDownload).map(({ name, size, browser_download_url }) => ({ name, size, browser_download_url })),
  }));
  await writeFile(path.join(data, "releases.json"), `${JSON.stringify(releases, null, 1)}\n`);
} catch (error) {
  console.warn(`Kept what was saved about GitHub: ${error.message}`);
}
