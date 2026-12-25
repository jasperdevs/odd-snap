// Gives every page in every language its own address, like /de/downloads/, with its own title and description, so links
// and search results open there. Also writes the text of the page into it, because search engines and AI
// assistants often do not run the script that draws the page, and 404.html, llms.txt, robots.txt and sitemap.xml.
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { checkPosts, dateText, questionsIn, readPosts } from "./blog.mjs";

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

const { apps, rows } = JSON.parse(await readFile(path.resolve(scriptDir, "../src/data/comparison.json"), "utf8"));
const repo = "https://github.com/jasperdevs/odd-snap";
const store = "https://apps.microsoft.com/detail/9n2jbw0twhp4";
const posts = await readPosts();
await checkPosts(posts);
const newest = `${repo}/releases/latest/download/App-OddSnap-`;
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
  return `<h1>OddSnap: ${escape(s["home.tagline"])}</h1><p>${escape(s["home.desc"])}</p>`
    + `<p><a href="${repo}/releases/latest">${escape(s["home.download"])}</a> <a href="${repo}">GitHub</a></p>`
    + `<h2>${escape(s["home.everything"])}</h2>${list(features)}<h2>${escape(s["home.good"])}</h2>${list(facts)}`
    + `<h2>${escape(s["home.compare"])}</h2><table>${row(["", ...apps], "th")}${comparison.map((cells) => row(cells, "td")).join("")}</table><p>${escape(s["home.compareNote"])} ${escape(s["home.compareSizes"])}</p>`
    + `<h2>${escape(s["home.questions"])}</h2>${list(questions)}`;
}

const releases = JSON.parse(await readFile(path.resolve(scriptDir, "../src/data/releases.json"), "utf8"));
const numbers = JSON.parse(await readFile(path.resolve(scriptDir, "../src/data/numbers.json"), "utf8"));

/** Every page: its address, and what it says in a language. */
const paragraphs = (texts) => texts.map((text) => `<p>${escape(text.replace(/[[\]]/g, ""))}</p>`).join("");
const pages = [
  { path: "", title: (s) => s["meta.title"], about: (s) => s["meta.desc"], text: asHtml },
  {
    path: "downloads/", title: (s) => `${s["nav.downloads"]} - OddSnap`, about: (s) => `${s["dl.intro"]} ${s["meta.desc"]}`,
    text: (s) => `<h1>${escape(s["nav.downloads"])}</h1>${paragraphs([s["dl.windows"], s["dl.dotnet"], s["dl.mac"], s["dl.linux"]])}<ul>${releases[0].assets.map(({ name, browser_download_url }) => `<li><a href="${browser_download_url}">${name}</a></li>`).join("")}</ul>`
      + `<p>${escape(s["dl.install"])}: <code>winget install --id JasperDevs.OddSnap -e</code></p><p><a href="${store}">${escape(s["dl.store"])}</a></p>`,
  },
  {
    path: "donate/", title: (s) => `${s["nav.donate"]} - OddSnap`, about: (s) => s["dn.intro"],
    text: (s) => `<h1>${escape(s["nav.donate"])}</h1>${paragraphs([s["dn.intro"], s["dn.kofi.d"], s["dn.paypal.d"], s["dn.star.d"]])}`,
  },
  {
    // The Microsoft Store reads this one without running the script that draws the page.
    path: "privacy/", title: (s) => `${s["foot.privacy"]} - OddSnap`, about: (s) => s["pv.intro"],
    text: (s) => `<h1>${escape(s["foot.privacy"])}</h1>${paragraphs([s["pv.intro"]])}`
      + Object.keys(en).filter((key) => /^pv\.\w+\./.test(key)).map((key) => key.endsWith(".t") ? `<h2>${escape(s[key])}</h2>` : paragraphs([s[key]])).join(""),
  },
];

// English is at / and not at /en/ too, or search engines see the same page twice and split what they know about it.
const address = (code, page) => `${site}${code === "en" ? "" : `${code.toLowerCase()}/`}${page}`;

/** What the app is, in a form that search engines read. */
function structured(code) {
  const s = strings[code];
  const { features, questions } = contents(s);
  return {
    "@context": "https://schema.org",
    "@graph": [
      { "@type": "WebSite", "@id": `${site}#website`, name: "OddSnap", url: site, inLanguage: languages.map((language) => language.code) },
      {
        "@type": "SoftwareApplication", "@id": `${site}#app`, name: "OddSnap", url: address(code, ""), inLanguage: code, description: s["meta.desc"],
        applicationCategory: "UtilitiesApplication", operatingSystem: "Windows 10, Windows 11, macOS 13, Linux",
        softwareVersion: releases[0].tag_name.replace(/^v/, ""), datePublished: releases[0].published_at.slice(0, 10), releaseNotes: releases[0].html_url,
        downloadUrl: `${site}downloads/`, license: "https://www.gnu.org/licenses/gpl-3.0.html",
        isAccessibleForFree: true, offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
        image: `${site}assets/site/icon-512.png`, screenshot: ["editor", "scrolling", "backgrounds"].map((name) => `${site}assets/site/${name}-still.webp`),
        featureList: features.map(([name]) => name), sameAs: [repo, store], author: { "@type": "Person", name: "jasperdevs", url: "https://github.com/jasperdevs" },
        interactionStatistic: { "@type": "InteractionCounter", interactionType: "https://schema.org/DownloadAction", userInteractionCount: numbers.downloads },
      },
      { "@type": "FAQPage", "@id": `${address(code, "")}#questions`, inLanguage: code, mainEntity: questions.map(([name, text]) => ({ "@type": "Question", name, acceptedAnswer: { "@type": "Answer", text } })) },
    ],
  };
}

const indexPath = path.join(docsDir, "index.html");
const html = (await readFile(indexPath, "utf8")).replace(/\r\n/g, "\n");
const swap = (text, from, to) => {
  if (!text.includes(from)) throw new Error(`The page has no ${from}`);
  return text.replaceAll(from, () => to);
};
const root = '<div id="root"></div>';
const canonical = `<link rel="canonical" href="${site}" />`;
const openGraphUrl = `<meta property="og:url" content="${site}" />`;
const attribute = (text) => escape(text).replace(/"/g, "&quot;");

// The files of the fonts and of the language are asked for right away, not after the script has found out it needs them.
const built = await readdir(path.join(docsDir, "assets"));
const font = built.find((name) => /^onest-latin-wght-normal-.*\.woff2$/.test(name));
const systemFont = /const systemFont = \[([^\]]*)\]/.exec(await readFile(path.join(i18nDir, "index.ts"), "utf8"))[1];
// The font of the headings, except in the languages whose letters it doesn't have.
const headings = built.find((name) => /^Oddface-Regular-.*\.woff2$/.test(name));
const without = [.../html:not\(((?::lang\([\w-]+\)(?:, )?)+)\)/.exec(await readFile(path.resolve(scriptDir, "../src/index.css"), "utf8"))[1].matchAll(/\(([\w-]+)\)/g)].map((found) => found[1]);
if (!headings) throw new Error("The site has no Oddface");
function early(code) {
  const words = built.find((name) => name.startsWith(`${code}-`) && /^-[\w-]{8}\.js$/.test(name.slice(code.length)));
  if (code !== "en" && !words) throw new Error(`The site has no file for ${code}`);
  return [
    systemFont.includes(`"${code}"`) || !font ? "" : `<link rel="preload" href="/assets/${font}" as="font" type="font/woff2" crossorigin />`,
    without.includes(code.split("-")[0]) ? "" : `<link rel="preload" href="/assets/${headings}" as="font" type="font/woff2" crossorigin />`,
    words ? `<link rel="modulepreload" crossorigin href="/assets/${words}" />` : "",
  ].filter(Boolean);
}

function write(code, { path: page, title, about, text }) {
  const s = strings[code];
  const alternates = [
    `<link rel="alternate" hreflang="x-default" href="${address("en", page)}" />`,
    ...languages.map((language) => `<link rel="alternate" hreflang="${language.code}" href="${address(language.code, page)}" />`),
  ];
  let out = swap(html, '<html lang="en">', `<html lang="${code}"${rightToLeft.includes(code) ? ' dir="rtl"' : ""}>`);
  out = swap(out, canonical, [`<link rel="canonical" href="${address(code, page)}" />`, ...alternates, ...early(code)].join("\n    "));
  out = swap(out, openGraphUrl, `<meta property="og:url" content="${address(code, page)}" />`);
  out = swap(out, en["meta.title"], attribute(title(s)));
  out = swap(out, en["meta.desc"], attribute(about(s)));
  out = swap(out, "</head>", `${page ? "" : `  <script type="application/ld+json">${JSON.stringify(structured(code)).replace(/</g, "\\u003c")}</script>\n  `}</head>`);
  return swap(out, root, `${root}\n    <noscript>${text(s)}</noscript>`);
}

const save = async (folder, text) => {
  await mkdir(path.join(docsDir, folder), { recursive: true });
  await writeFile(path.join(docsDir, folder, "index.html"), text);
};
for (const page of pages) {
  await save(page.path, write("en", page));
  for (const { code } of languages) await save(`${code.toLowerCase()}/${page.path}`, write(code, page));
}

// The blog is only in English. Its text is in the page itself, where it can be read before the script has drawn the rest.
const blogAbout = "Guides and comparisons about screenshots and recordings on Windows, Mac, and Linux.";
const card = ({ about }) => `<article class="post-card"><img src="/assets/site/${about.picture}-still.webp" alt="" width="1200" height="800" loading="lazy" /><div><p class="kind">${about.group}</p><h2><a href="/blog/${about.slug}/">${escape(about.title)}</a></h2><p>${escape(about.description)}</p><p class="when">${dateText(about.updated)}</p></div></article>`;
function writeEnglish(page, title, about, structure, body) {
  let out = swap(html, canonical, [`<link rel="canonical" href="${site}${page}" />`, `<link rel="alternate" type="application/rss+xml" title="OddSnap" href="${site}blog/feed.xml" />`, ...early("en")].join("\n    "));
  out = swap(out, openGraphUrl, `<meta property="og:url" content="${site}${page}" />`);
  out = swap(out, en["meta.title"], attribute(title));
  out = swap(out, en["meta.desc"], attribute(about));
  out = swap(out, "</head>", `  <script type="application/ld+json">${JSON.stringify({ "@context": "https://schema.org", "@graph": structure }).replace(/</g, "\\u003c")}</script>\n  </head>`);
  return swap(out, root, `<div id="root"><header class="nav"><div class="wrap"><a class="brand" href="/">OddSnap</a></div></header><main>${body}</main></div>`);
}
const crumbs = (...parts) => ({ "@type": "BreadcrumbList", itemListElement: parts.map(([name, page], i) => ({ "@type": "ListItem", position: i + 1, name, item: `${site}${page}` })) });
const publisher = { "@type": "Organization", name: "OddSnap", url: site, logo: `${site}assets/site/icon-512.png` };
await save("blog", writeEnglish("blog/", "Blog - OddSnap", blogAbout,
  [{ "@type": "Blog", name: "OddSnap blog", url: `${site}blog/`, description: blogAbout, publisher, blogPost: posts.map(({ about }) => ({ "@type": "BlogPosting", headline: about.title, url: `${site}blog/${about.slug}/`, datePublished: about.date })) }, crumbs(["OddSnap", ""], ["Blog", "blog/"])],
  `<div class="wrap blog"><header class="blog-header"><h1>Blog</h1><p>${blogAbout}</p></header><div class="posts">${posts.map(card).join("")}</div></div>`));
for (const { about, html: text } of posts) {
  const page = `blog/${about.slug}/`, asked = questionsIn(text);
  await save(`blog/${about.slug}`, writeEnglish(page, `${about.title} - OddSnap`, about.description, [
    { "@type": "BlogPosting", headline: about.title, description: about.description, url: `${site}${page}`, mainEntityOfPage: `${site}${page}`, datePublished: about.date, dateModified: about.updated, inLanguage: "en", image: `${site}assets/site/${about.picture}-still.webp`, author: publisher, publisher },
    crumbs(["OddSnap", ""], ["Blog", "blog/"], [about.title, page]),
    ...(asked.length ? [{ "@type": "FAQPage", mainEntity: asked.map(([name, answer]) => ({ "@type": "Question", name, acceptedAnswer: { "@type": "Answer", text: answer } })) }] : []),
  ], `<article class="wrap post"><header class="post-header"><p class="kind"><a href="/blog/">Blog</a> / ${about.group}</p><h1>${escape(about.title)}</h1><p class="intro">${escape(about.description)}</p><p class="by">OddSnap<span>${dateText(about.updated)}</span><span>${about.minutes} min read</span></p></header><div class="post-text">${text}</div></article>`));
}
await writeFile(path.join(docsDir, "blog/feed.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom"><channel>
<title>OddSnap blog</title><link>${site}blog/</link><description>${blogAbout}</description><language>en</language>
<atom:link href="${site}blog/feed.xml" rel="self" type="application/rss+xml" />
${posts.map(({ about }) => `<item><title>${escape(about.title)}</title><link>${site}blog/${about.slug}/</link><guid>${site}blog/${about.slug}/</guid><pubDate>${new Date(`${about.date}T12:00:00Z`).toUTCString()}</pubDate><description>${escape(about.description)}</description></item>`).join("\n")}
</channel></rss>
`);

// An address that does not exist: the site itself says so, and search engines leave it out.
const lost = swap(swap(html, canonical, '<meta name="robots" content="noindex" />'), en["meta.title"], "404 - OddSnap");
await writeFile(path.join(docsDir, "404.html"), swap(lost, root, `${root}\n    <noscript><p>${escape(en["nf.text"])} <a href="/">${escape(en["nf.back"])}</a></p></noscript>`));

const { features, facts, questions, comparison } = contents(en);
const items = (list) => list.map(([a, b]) => `- **${a}**: ${b}`).join("\n");
await writeFile(path.join(docsDir, "llms.txt"), `# OddSnap

> OddSnap is a free, open-source screenshot and screen recording app for Windows 10 and 11, macOS, and Linux. ${en["home.desc"]} It is a simpler alternative to ShareX, a free alternative to CleanShot X and Snagit, and does more than the Windows Snipping Tool.

- [Website](${site})
- [Downloads and what changed](${site}downloads/)
- Newest version: [Windows](${newest}Setup-x64.exe), [Mac with Apple silicon](${newest}Mac-arm64.dmg), [Mac with Intel](${newest}Mac-x64.dmg), [Linux](${newest}Linux-x64.AppImage)
- [Privacy](${site}privacy/)
- [Blog](${site}blog/)
- [Source code, GPL-3.0](${repo})
- Install on Windows with winget: winget install --id JasperDevs.OddSnap -e
- Microsoft Store: ${store}

## Features

${items(features)}

## Good to know

${items(facts)}

## Compared with ${apps.slice(1).join(", ")} (December 2026)

| | ${apps.join(" | ")} |
|${" --- |".repeat(apps.length + 1)}
${comparison.map((cells) => `| ${cells.join(" | ")} |`).join("\n")}

## Guides and comparisons

${posts.map(({ about }) => `- [${about.title}](${site}blog/${about.slug}/): ${about.description}`).join("\n")}

## Questions

${questions.map(([q, a]) => `### ${q}\n\n${a}`).join("\n\n")}
`);
await writeFile(path.join(docsDir, "robots.txt"), `User-agent: *\nAllow: /\n\nSitemap: ${site}sitemap.xml\n`);
await writeFile(path.join(docsDir, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${pages.flatMap((page) => languages.map(({ code }) => address(code, page.path))).map((url) => `  <url><loc>${url}</loc></url>`).join("\n")}
  <url><loc>${site}blog/</loc></url>
${posts.map(({ about }) => `  <url><loc>${site}blog/${about.slug}/</loc><lastmod>${about.updated}</lastmod></url>`).join("\n")}
</urlset>
`);
