import { useState } from "react";
import { Link } from "react-router";
import { dateText, groups, posts, stillOf, type About } from "../data/blog";

export function PostCard({ post, first }: { post: About; first?: boolean }) {
  return (
    <article className={`post-card ${first ? "first" : ""}`}>
      <img src={stillOf(post)} alt="" width={1200} height={800} loading={first ? "eager" : "lazy"} decoding="async" />
      <div>
        <p className="kind">{post.group}</p>
        <h2><Link to={`/blog/${post.slug}/`}>{post.title}</Link></h2>
        <p>{post.description}</p>
        <p className="when">{dateText(post.updated)} · {post.minutes} min read</p>
      </div>
    </article>
  );
}

/** The blog is only in English, and so is everything around it here. */
export default function Blog() {
  const [group, setGroup] = useState("");
  const shown = posts.filter((post) => !group || post.group === group);
  return (
    <div className="wrap blog" lang="en" dir="ltr">
      <header className="blog-header">
        <h1>Blog</h1>
        <p>Guides and comparisons about screenshots and recordings.</p>
        <div className="kinds" role="group" aria-label="Topics">
          {["", ...groups].map((name) => <button key={name} type="button" aria-pressed={group === name} onClick={() => setGroup(name)}>{name || "All"}</button>)}
        </div>
      </header>
      <div className="posts">
        {shown.map((post, i) => <PostCard key={post.slug} post={post} first={i === 0} />)}
      </div>
    </div>
  );
}
