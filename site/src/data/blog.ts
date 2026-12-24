import posts from "virtual:posts";

export type About = { slug: string; title: string; description: string; date: string; updated: string; group: string; picture: string; minutes: number };
export type Text = { html: string };

export { posts };
export const groups = ["Guides", "Comparisons"];

const texts = import.meta.glob<{ default: Text }>("../blog/*.md");
export const textOf = async (slug: string) => (await texts[`../blog/${slug}.md`]()).default;

export const dateText = (date: string) => new Date(`${date}T12:00:00Z`).toLocaleDateString("en-US", { year: "numeric", month: "long", day: "numeric", timeZone: "UTC" });
export const stillOf = (post: About) => `${import.meta.env.BASE_URL}assets/site/${post.picture}-still.webp`;

/** The ones to read next: of the same group, and always the same three for a post. */
export function nextTo(post: About) {
  const same = posts.filter((item) => item.group === post.group);
  const at = same.indexOf(post);
  return [1, 2, 3].map((n) => same[(at + n) % same.length]).filter((item, i, all) => item !== post && all.indexOf(item) === i);
}
