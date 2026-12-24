export type About = { slug: string; title: string; description: string; date: string; updated: string; group: string; picture: string; minutes: number };
export type Post = { about: About; order: number; html: string };
export const blogDir: string;
export function readPost(slug: string, file: string): Post;
export function readPosts(): Promise<Post[]>;
