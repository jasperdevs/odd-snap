// Draws the badges and the star chart of the README with the real numbers from GitHub. A workflow runs it every day and after a release.
// A picture on GitHub cannot load a font, so the letters are shapes (Onest, SIL Open Font License).
import { readFile, writeFile } from "node:fs/promises";

const folder = new URL("../assets/readme/", import.meta.url);
const { unitsPerEm, letters } = JSON.parse(await readFile(new URL("readme-badge-letters.json", import.meta.url), "utf8"));
const token = process.env.GITHUB_TOKEN;

async function ask(what, accept = "application/vnd.github+json") {
  const answer = await fetch(`https://api.github.com/repos/jasperdevs/odd-snap${what}`, {
    headers: { accept, ...(token && { authorization: `Bearer ${token}` }) }, signal: AbortSignal.timeout(20000),
  });
  if (!answer.ok) throw new Error(`GitHub said ${answer.status}`);
  return answer.json();
}

const line = 'fill="none" stroke="#0b2fb8" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"';
const icons = {
  version: `<path ${line} d="M12.500 3H4v8.500l9 9 8.500-8.500zM8 7.500v.01"/>`,
  downloads: `<path ${line} d="M12 3v12m0 0 5-5m-5 5-5-5M5 21h14"/>`,
  stars: '<path fill="#0b2fb8" d="m12 2.500 2.900 6.100 6.700.8-4.900 4.600 1.300 6.600-6-3.300-6 3.300 1.300-6.600L2.400 9.400l6.700-.8z"/>',
  license: `<path ${line} d="m8 7-5 5 5 5M16 7l5 5-5 5"/>`,
};

/** A line of text as shapes. Its x is the left side, the middle or the right side. */
function write(text, x, y, size, color, side = "left") {
  const scale = size / unitsPerEm;
  let width = 0, shapes = "";
  for (const letter of text) {
    const [step, shape] = letters[letter];
    if (shape) shapes += `<path transform="translate(${width} 0)" d="${shape}"/>`;
    width += step;
  }
  const left = x - width * scale * { left: 0, middle: 0.5, right: 1 }[side];
  return { width: width * scale, svg: `<g fill="${color}" transform="translate(${left.toFixed(1)} ${y}) scale(${scale} ${-scale})">${shapes}</g>` };
}

function badge(icon, text) {
  const words = write(text, 39, 22.3, 15, "#0b2fb8"), width = Math.ceil(39 + words.width + 14);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="34" viewBox="0 0 ${width} 34" role="img" aria-label="${text}"><title>${text}</title><rect width="${width}" height="34" rx="8" fill="#e3e9ff"/><g transform="translate(14 8.500) scale(.708)">${icons[icon]}</g>${words.svg}</svg>\n`;
}

const logo = "M23.7 71.7L22.7 73.1L21.8 75.0L21.3 76.6L21.0 78.6L21.0 80.3L21.3 82.4L21.9 84.4L22.8 86.2L100.5 190.1L101.8 192.3L102.9 194.8L103.5 197.3L103.8 199.7L103.7 202.5L103.3 205.0L102.6 207.3L101.4 209.8L100.0 211.9L98.4 213.7L96.3 215.5L94.1 216.8L91.9 217.8L89.8 218.4L36.0 231.1L33.0 232.6L30.5 234.8L28.8 237.2L27.7 240.3L27.3 243.2L27.4 269.9L27.9 272.4L28.6 274.3L30.0 276.5L31.4 278.0L33.7 279.8L36.8 281.0L89.7 293.5L93.0 294.6L95.3 295.8L97.2 297.2L98.9 298.8L100.4 300.7L101.7 302.7L102.8 305.2L103.4 307.5L103.8 310.1L103.7 313.0L103.1 316.3L102.1 319.1L100.6 321.7L23.5 424.6L21.9 427.5L21.1 430.4L21.0 433.3L21.7 436.5L23.0 439.2L24.5 441.1L42.3 459.6L44.0 460.8L45.9 461.6L48.0 462.2L49.6 462.4L51.7 462.3L53.4 462.0L55.4 461.3L56.9 460.6L177.3 376.7L179.3 375.5L181.7 374.5L184.1 373.9L186.4 373.7L188.8 373.7L191.2 374.0L193.4 374.7L195.6 375.6L197.7 376.9L199.5 378.3L201.2 380.0L202.6 381.9L204.3 385.0L230.2 448.1L231.8 450.6L233.9 452.7L236.0 454.0L238.8 455.0L241.7 455.3L271.1 455.3L273.6 454.9L275.5 454.2L277.4 453.2L279.0 451.8L280.7 450.0L281.9 447.8L307.6 385.0L308.6 382.9L310.0 381.0L311.5 379.1L313.0 377.8L314.9 376.4L316.8 375.4L319.0 374.5L321.3 373.9L323.3 373.7L326.3 373.7L329.2 374.2L332.0 375.2L334.6 376.7L454.3 460.1L456.9 461.5L460.2 462.3L463.1 462.3L466.0 461.6L469.0 460.1L470.9 458.4L488.2 440.2L489.4 438.5L490.2 436.5L490.7 434.9L490.9 432.9L490.9 430.8L490.6 429.1L490.0 427.5L489.1 425.7L411.4 321.8L410.2 319.8L409.2 317.4L408.4 314.8L408.1 312.2L408.2 309.5L408.6 306.9L409.5 304.3L410.5 302.2L411.8 300.2L413.5 298.2L415.6 296.5L417.8 295.1L420.0 294.1L422.1 293.5L475.9 280.8L478.9 279.3L481.4 277.1L483.3 274.3L484.3 271.6L484.6 268.7L484.5 242.0L484.0 239.5L483.3 237.6L482.0 235.5L480.5 233.9L478.2 232.2L475.1 230.9L422.2 218.5L418.9 217.3L416.8 216.2L414.9 214.9L413.0 213.1L411.5 211.3L410.2 209.2L409.1 206.7L408.5 204.4L408.1 201.9L408.2 198.9L408.7 196.0L409.8 192.8L411.3 190.2L488.4 87.3L490.0 84.4L490.9 81.1L490.9 78.2L490.2 75.4L489.0 72.7L487.4 70.8L469.6 52.3L467.9 51.2L466.0 50.3L463.9 49.7L462.3 49.5L460.2 49.6L458.5 49.9L456.9 50.4L455.0 51.4L334.6 135.3L332.6 136.4L330.4 137.3L328.1 137.9L325.5 138.2L323.1 138.2L320.8 137.9L318.5 137.2L316.3 136.3L314.2 135.1L312.4 133.6L310.7 131.9L309.3 130.0L307.6 126.9L281.7 63.8L280.1 61.3L278.0 59.2L275.5 57.7L273.1 56.9L270.2 56.6L240.8 56.6L238.4 57.0L236.4 57.7L234.5 58.8L232.9 60.1L231.3 62.0L230.0 64.1L204.3 126.9L203.3 129.0L202.2 130.6L200.7 132.5L199.1 134.0L197.2 135.4L195.1 136.5L192.9 137.4L191.0 137.9L188.6 138.2L185.6 138.2L182.7 137.7L179.9 136.7L177.3 135.3L57.6 51.8L55.0 50.4L52.2 49.7L48.8 49.6L45.5 50.4L42.9 51.8L41.0 53.5L23.7 71.7ZM337.9 188.3L340.2 188.8L342.9 189.8L345.0 191.0L347.1 192.9L348.9 195.2L350.0 197.3L350.7 199.6L351.0 202.0L351.1 309.5L350.6 312.8L349.3 315.9L347.4 318.6L345.3 320.6L343.3 321.9L341.6 322.7L339.3 323.4L336.9 323.6L175.5 323.6L172.2 323.2L169.0 322.1L166.2 320.3L163.9 317.9L162.6 315.9L161.6 313.7L161.0 311.4L160.8 309.5L160.8 202.4L161.3 199.1L162.4 196.4L164.2 193.6L166.6 191.3L168.6 190.0L170.8 189.1L173.1 188.5L175.0 188.3L337.9 188.3Z";

/** How the stars grew, one point for each day. */
function chart(dates) {
  const width = 1200, height = 460, left = 96, right = 1080, top = 70, bottom = 384, day = 86400000;
  const last = Date.now(), total = dates.length;
  // The long time with only a star or two says nothing, so it starts when a twentieth of them was there.
  const first = Math.floor(dates[Math.floor(total / 20)] / day) * day - day;
  const x = time => left + (right - left) * (time - first) / (last - first);
  const step = [1, 2, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000].find(size => total / size <= 5) ?? 25000;
  const highest = Math.max(total, step), y = count => bottom - (bottom - top) * count / highest;

  let count = dates.filter(date => date < first).length;
  const points = [`${left} ${y(count).toFixed(1)}`];
  for (let time = first; time < last; time += day) {
    while (count < total && dates[count] < time + day) count++;
    points.push(`${x(Math.min(time + day, last)).toFixed(1)} ${y(count).toFixed(1)}`);
  }

  let lines = "", names = "";
  for (let value = 0; value <= highest; value += step) {
    lines += `<path stroke="#fff" stroke-opacity="${value ? 0.16 : 0.5}" stroke-width="1.500" d="M${left} ${y(value).toFixed(1)}H${right}"/>`;
    names += write(value.toLocaleString("en-US"), left - 18, y(value) + 7, 20, "#c3d0ff", "right").svg;
  }
  const days = (last - first) / day, name = (time, options) => new Date(time).toLocaleString("en-US", { ...options, timeZone: "UTC" });
  const label = (time, text) => names += write(text, x(time), bottom + 38, 20, "#c3d0ff", "middle").svg;
  if (days < 120) {
    const every = Math.max(1, Math.ceil(days / 7));
    for (let time = first + day; time < last; time += every * day) label(time, name(time, { month: "short", day: "numeric" }));
  } else {
    const start = new Date(first), every = Math.ceil(days / 30.4 / 8);
    for (let next = 1, time; (time = Date.UTC(start.getUTCFullYear(), start.getUTCMonth() + next, 1)) < last; next += every)
      label(time, name(time, new Date(time).getUTCMonth() ? { month: "short" } : { year: "numeric" }));
  }

  const [endX, endY] = [right, y(total)], title = `${total.toLocaleString("en-US")} ${total === 1 ? "star" : "stars"} on GitHub`;
  const number = total.toLocaleString("en-US"), pill = write(number, 0, 0, 24, "#0b2fb8").width + 28;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" role="img" aria-label="${title}"><title>${title}</title>
<defs><clipPath id="card"><rect width="${width}" height="${height}" rx="16"/></clipPath><linearGradient id="under" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".34"/><stop offset="1" stop-color="#fff" stop-opacity=".02"/></linearGradient></defs>
<g clip-path="url(#card)"><rect width="${width}" height="${height}" fill="#0b2fb8"/><path fill="#1b44d2" fill-rule="evenodd" transform="translate(120 -70) rotate(-10 256 256) scale(1.200)" d="${logo}"/></g>
${lines}<path fill="url(#under)" d="M${left} ${bottom}L${points.join("L")}V${bottom}Z"/><path fill="none" stroke="#fff" stroke-width="5" stroke-linejoin="round" stroke-linecap="round" d="M${points.join("L")}"/>
<circle cx="${endX}" cy="${endY}" r="10" fill="#fff" stroke="#0b2fb8" stroke-width="4"/><rect x="${endX + 20}" y="${endY - 20}" width="${pill}" height="40" rx="8" fill="#fff"/>${write(number, endX + 34, endY + 8.5, 24, "#0b2fb8").svg}${names}</svg>\n`;
}

const { stargazers_count: stars } = await ask("");
const { tag_name: version } = await ask("/releases/latest");
let downloads = 0;
for (let page = 1, more = true; more; page++) {
  const releases = await ask(`/releases?per_page=100&page=${page}`);
  // Only installers and portable versions are downloads. GitHub's own total also counts every update check.
  for (const { assets } of releases) for (const { name, download_count } of assets) if (/\.(exe|zip|dmg|AppImage)$/i.test(name)) downloads += download_count;
  more = releases.length === 100;
}

const texts = { version, downloads: `${downloads.toLocaleString("en-US")} downloads`, stars: `${stars.toLocaleString("en-US")} ${stars === 1 ? "star" : "stars"}`, license: "GPL-3.0" };
for (const [name, text] of Object.entries(texts)) await writeFile(new URL(`${name}.svg`, folder), badge(name, text));

const dates = [];
for (let page = 1, more = stars > 0; more; page++) {
  const people = await ask(`/stargazers?per_page=100&page=${page}`, "application/vnd.github.star+json");
  dates.push(...people.map(({ starred_at }) => Date.parse(starred_at)));
  more = people.length === 100 && page < 400; // GitHub shows no more than 400 pages
}
if (dates.length) await writeFile(new URL("star-history.svg", folder), chart(dates.sort((a, b) => a - b)));
console.log(Object.values(texts).join(", "));
