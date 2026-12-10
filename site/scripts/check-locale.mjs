// node scripts/check-locale.mjs [de fr ...]  Says what is wrong with a translation. Without languages, it checks them all.
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const i18nDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../src/i18n");
const marks = (text) => (text.match(/\{\w+\}|[[\]]/g) ?? []).sort().join(" ");
const en = JSON.parse(await readFile(path.join(i18nDir, "en.json"), "utf8"));
const enKeys = Object.keys(en);
let bad = false;
const say = (line) => { bad = true; console.log(line); };

const all = JSON.parse(await readFile(path.join(i18nDir, "languages.json"), "utf8")).map((item) => item.code).filter((code) => code !== "en");
const asked = process.argv.slice(2);

for (const code of asked.length ? asked : all) {
  let raw, json;
  try {
    raw = await readFile(path.join(i18nDir, "locales", `${code}.json`), "utf8");
    json = JSON.parse(raw);
  } catch (error) {
    say(`${code}: ${error.message}`);
    continue;
  }
  if (raw.charCodeAt(0) === 0xfeff) say(`${code}: starts with a BOM`);
  const keys = Object.keys(json);
  if (keys.join("|") !== enKeys.join("|")) say(`${code}: keys are not the same, or not in the same order, as en.json`);
  for (const key of enKeys) {
    const text = json[key];
    if (typeof text !== "string" || !text.trim()) { say(`${code}: ${key} is missing`); continue; }
    if (marks(text) !== marks(en[key])) say(`${code}: ${key} should have exactly ${marks(en[key]) || "no placeholders or brackets"}`);
    if (text !== text.trim()) say(`${code}: ${key} has a space at an end`);
    if (key.startsWith("meta.") && /[<>&"]/.test(text)) say(`${code}: ${key} cannot have < > & or "`);
    if (text === en[key] && en[key].split(" ").length > 3) say(`${code}: ${key} is still English`);
  }
  if (!bad && asked.length) console.log(`${code}: ok, ${keys.length} strings`);
}
process.exit(bad ? 1 : 0);
