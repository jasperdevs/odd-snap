// Gives every language its own address, like /odd-snap/de/, with its own title and description, so links and search
// results open in that language.
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const docsDir = path.resolve(scriptDir, "../../docs");
const i18nDir = path.resolve(scriptDir, "../src/i18n");
const site = "https://jasperdevs.github.io/odd-snap/";
const rightToLeft = ["ar", "he"];

const readJson = async (file) => JSON.parse(await readFile(path.join(i18nDir, file), "utf8"));
const en = await readJson("en.json");
const languages = await readJson("languages.json");
const strings = { en };
for (const { code } of languages) {
  if (code !== "en") strings[code] = await readJson(`locales/${code}.json`);
}

const address = (code) => `${site}${code.toLowerCase()}/`;
const alternates = [
  `<link rel="alternate" hreflang="x-default" href="${site}" />`,
  ...languages.map(({ code }) => `<link rel="alternate" hreflang="${code}" href="${address(code)}" />`),
].join("\n    ");

const indexPath = path.join(docsDir, "index.html");
const canonical = `<link rel="canonical" href="${site}" />`;
const html = (await readFile(indexPath, "utf8")).replace(/\r\n/g, "\n").replace(canonical, `${canonical}\n    ${alternates}`);
await writeFile(indexPath, html);

for (const { code } of languages) {
  const page = html
    .replace('<html lang="en">', `<html lang="${code}"${rightToLeft.includes(code) ? ' dir="rtl"' : ""}>`)
    .replace(canonical, `<link rel="canonical" href="${address(code)}" />`)
    .replace(`<meta property="og:url" content="${site}" />`, `<meta property="og:url" content="${address(code)}" />`)
    .replaceAll(en["meta.title"], strings[code]["meta.title"])
    .replaceAll(en["meta.desc"], strings[code]["meta.desc"]);
  const folder = path.join(docsDir, code.toLowerCase());
  await mkdir(folder, { recursive: true });
  await writeFile(path.join(folder, "index.html"), page);
}
