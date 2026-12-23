// Gives every language its own address, like /de/, with its own title and description, so links and search
// results open in that language. Also writes the text of the home page into it, because search engines and AI
// assistants often do not run the script that draws the page, and 404.html, llms.txt, robots.txt and sitemap.xml.
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const docsDir = path.resolve(scriptDir, "../../docs");
const i18nDir = path.resolve(scriptDir, "../src/i18n");
const site = "https://getoddsnap.com/";
const rightToLeft = ["ar", "he"];

const readJson = async (file) => JSON.parse(await readFile(path.join(i18nDir, file), "utf8"));
const en = await readJson("en.json");
const languages = await readJson("languages.json");
const strings = { en };
for (const { code } of languages) {
  if (code !== "en") strings[code] = await readJson(`locales/${code}.json`);
}

const rows = JSON.parse(await readFile(path.resolve(scriptDir, "../src/data/comparison.json"), "utf8"));
const repo = "https://github.com/jasperdevs/odd-snap";
const escape = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** What the home page says, in the order it says it. */
function contents(s) {
  const pairs = (keys, first, second) => keys.map((key) => [s[key + first], s[key + second]]);
  const keysOf = (start, end) => Object.keys(en).filter((key) => key.startsWith(start) && key.endsWith(end)).map((key) => key.slice(0, -end.length));
  return {
    features: pairs(keysOf("f.", ".t"), ".t", ".d"),
    facts: pairs(keysOf("fact.", ".t"), ".t", ".d"),
    questions: pairs(keysOf("q.", ".q"), ".q", ".a"),
    comparison: rows.map(([feature, ...cells]) => [s[feature], ...cells.map(([mark, note]) => [mark && s[`c.${mark}`], note && (s[note] ?? note)].filter(Boolean).join(": "))]),
  };
}

function asHtml(s) {
  const { features, facts, questions, comparison } = contents(s);
  const list = (items) => `<dl>${items.map(([a, b]) => `<dt>${escape(a)}</dt><dd>${escape(b)}</dd>`).join("")}</dl>`;
  const row = (cells, tag) => `<tr>${cells.map((cell) => `<${tag}>${escape(cell)}</${tag}>`).join("")}</tr>`;
  return `<noscript><h1>OddSnap: ${escape(s["home.tagline"])}</h1><p>${escape(s["home.desc"])}</p>`
    + `<p><a href="${repo}/releases/latest">${escape(s["home.download"])}</a> <a href="${repo}">GitHub</a></p>`
    + `<h2>${escape(s["home.everything"])}</h2>${list(features)}<h2>${escape(s["home.good"])}</h2>${list(facts)}`
    + `<h2>${escape(s["home.compare"])}</h2><table>${row(["", "OddSnap", "Snipping Tool", "ShareX"], "th")}${comparison.map((cells) => row(cells, "td")).join("")}</table><p>${escape(s["home.compareNote"])}</p>`
    + `<h2>${escape(s["home.questions"])}</h2>${list(questions)}</noscript>`;
}

const address = (code) => `${site}${code.toLowerCase()}/`;
const alternates = [
  `<link rel="alternate" hreflang="x-default" href="${site}" />`,
  ...languages.map(({ code }) => `<link rel="alternate" hreflang="${code}" href="${address(code)}" />`),
].join("\n    ");

const indexPath = path.join(docsDir, "index.html");
const canonical = `<link rel="canonical" href="${site}" />`;
const html = (await readFile(indexPath, "utf8")).replace(/\r\n/g, "\n").replace(canonical, `${canonical}\n    ${alternates}`);
const root = '<div id="root"></div>';
if (!html.includes(root)) throw new Error("The page has no empty root to put its text next to");

for (const { code } of languages) {
  const page = html
    .replace('<html lang="en">', `<html lang="${code}"${rightToLeft.includes(code) ? ' dir="rtl"' : ""}>`)
    .replace(canonical, `<link rel="canonical" href="${address(code)}" />`)
    .replace(`<meta property="og:url" content="${site}" />`, `<meta property="og:url" content="${address(code)}" />`)
    .replaceAll(en["meta.title"], strings[code]["meta.title"])
    .replaceAll(en["meta.desc"], strings[code]["meta.desc"]);
  const text = asHtml(strings[code]);
  if (code === "en") await writeFile(indexPath, html.replace(root, () => `${root}\n    ${text}`));
  const folder = path.join(docsDir, code.toLowerCase());
  await mkdir(folder, { recursive: true });
  await writeFile(path.join(folder, "index.html"), page.replace(root, () => `${root}\n    ${text}`));
}

// The privacy policy at an address of its own, because the Microsoft Store and other checks do not run the script that
// draws the page, and to them everything after a # is the home page. Everybody else goes on to the real page.
const policy = Object.keys(en).filter((key) => /^pv\.\w+\./.test(key))
  .map((key) => key.endsWith(".t") ? `<h2>${escape(en[key])}</h2>` : `<p>${escape(en[key].replace(/[[\]]/g, ""))}</p>`).join("\n      ");
await mkdir(path.join(docsDir, "privacy"), { recursive: true });
await writeFile(path.join(docsDir, "privacy", "index.html"), `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta name="color-scheme" content="light dark" />
    <link rel="canonical" href="${site}privacy/" />
    <title>Privacy - OddSnap</title>
    <script>location.replace("/#/privacy");</script>
  </head>
  <body>
    <noscript>
      <h1>Privacy</h1>
      <p>${escape(en["pv.intro"])}</p>
      ${policy}
    </noscript>
  </body>
</html>
`);

// An address that does not exist. The page's own addresses come after a #, so /downloads goes to /#/downloads, and
// anything it does not know shows its own "This page doesn't exist".
await writeFile(path.join(docsDir, "404.html"), `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta name="robots" content="noindex" />
    <meta name="color-scheme" content="light dark" />
    <title>404 - OddSnap</title>
    <script>
      const parts = location.pathname.split("/").filter(Boolean);
      const language = ${JSON.stringify(languages.map(({ code }) => code.toLowerCase()))}.includes(parts[0]?.toLowerCase()) ? parts.shift().toLowerCase() + "/" : "";
      location.replace("/" + language + "#/" + (parts.join("/") || "404"));
    </script>
  </head>
  <body>
    <noscript><p>${escape(en["nf.text"])} <a href="/">${escape(en["nf.back"])}</a></p></noscript>
  </body>
</html>
`);

const { features, facts, questions, comparison } = contents(en);
const items = (list) => list.map(([a, b]) => `- **${a}**: ${b}`).join("\n");
await writeFile(path.join(docsDir, "llms.txt"), `# OddSnap

> OddSnap is a free, open-source screenshot and screen recording app for Windows 10 and 11. ${en["home.desc"]} It is a simpler alternative to ShareX and does more than the Windows Snipping Tool.

- Website: ${site}
- Download: ${repo}/releases/latest
- Install: winget install --id JasperDevs.OddSnap -e
- Source code (GPL-3.0): ${repo}

## Features

${items(features)}

## Good to know

${items(facts)}

## Compared with Snipping Tool and ShareX (December 2026)

| | OddSnap | Snipping Tool | ShareX |
| --- | --- | --- | --- |
${comparison.map((cells) => `| ${cells.join(" | ")} |`).join("\n")}

## Questions

${questions.map(([q, a]) => `### ${q}\n\n${a}`).join("\n\n")}
`);
await writeFile(path.join(docsDir, "robots.txt"), `User-agent: *\nAllow: /\n\nSitemap: ${site}sitemap.xml\n`);
await writeFile(path.join(docsDir, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${[site, ...languages.map(({ code }) => address(code))].map((url) => `  <url><loc>${url}</loc></url>`).join("\n")}
</urlset>
`);
