import en from "./en.json";
import languages from "./languages.json";

export { languages };
export type Key = keyof typeof en;

// One file per language, fetched only when that language is shown.
const files = import.meta.glob<{ default: Record<string, string> }>("./locales/*.json");
const base = import.meta.env.BASE_URL;
const rightToLeft = ["ar", "he"];
// Neither of the site's fonts has these letters. A word in two fonts is hard to read, and the pixel font's
// stand-in is a typewriter font, which pulls Arabic letters apart.
const systemFont = ["ar", "el", "he", "hi", "ja", "ko", "th", "vi", "zh-Hans", "zh-Hant"];

const slug = (code: string) => code.toLowerCase();

/** /de/ is German. Without a language in the address, it is the browser's. */
function fromAddress() {
  const first = location.pathname.slice(base.length).split("/")[0].toLowerCase();
  return languages.find((item) => slug(item.code) === first)?.code;
}

function fromBrowser() {
  for (const tag of navigator.languages ?? [navigator.language]) {
    const lower = tag.toLowerCase();
    const primary = lower.split("-")[0];
    const exact = languages.find((item) => slug(item.code) === lower);
    if (exact) return exact.code;
    if (primary === "zh") return /-(tw|hk|mo|hant)/.test(lower) ? "zh-Hant" : "zh-Hans";
    if (primary === "pt") return "pt-BR";
    if (primary === "no" || primary === "nn") return "nb";
    if (primary === "sr") return "sr-Latn";
    const sameLanguage = languages.find((item) => item.code === primary);
    if (sameLanguage) return sameLanguage.code;
  }
}

const chosen = fromAddress();
export const language = chosen ?? fromBrowser() ?? "en";
/** Where the pages of this address start: / or /de/. */
export const start = chosen ? `${base}${slug(chosen)}/` : base;

/** The blog is only in English, at one address. */
export const blog = `${base}blog/`;

const direction = rightToLeft.includes(language) ? "rtl" : "ltr";

let strings: Record<string, string> = en;

/** Call once, before anything is drawn. Text that is not translated yet stays English. */
export async function loadLanguage() {
  const load = files[`./locales/${language}.json`];
  if (load) strings = { ...en, ...(await load()).default };
  const html = document.documentElement;
  html.lang = language;
  html.dir = direction;
  html.classList.toggle("system-font", systemFont.includes(language));
}

export function t(key: Key, values?: Record<string, string | number>) {
  const text = strings[key];
  return values ? text.replace(/\{(\w+)\}/g, (whole, name) => String(values[name] ?? whole)) : text;
}

/** For a sentence with a link in it, written as "before [the link] after". */
export function linked(key: Key): [string, string, string] {
  const [, before, link, after] = /^(.*)\[(.*)\](.*)$/s.exec(t(key)) ?? ["", t(key), "", ""];
  return [before, link, after];
}

/** The same page in another language. */
export function addressIn(code: string) {
  return `${base}${slug(code)}/${location.pathname.slice(start.length)}`;
}
