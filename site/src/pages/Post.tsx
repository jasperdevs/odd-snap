import { useEffect, useState, type MouseEvent } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { DownloadIcon } from "../components/Icons";
import Logo from "../components/Logo";
import { dateText, nextTo, posts, textOf, type Text } from "../data/blog";
import { PostCard } from "./Blog";
import NotFound from "./NotFound";

export default function Post() {
  const { slug } = useParams();
  const post = posts.find((item) => item.slug === slug);
  const [text, setText] = useState<Text & { slug: string }>();
  const navigate = useNavigate();

  useEffect(() => {
    if (!post) return;
    document.title = `${post.title} - OddSnap`;
    let still = true;
    textOf(post.slug).then((loaded) => { if (still) setText({ ...loaded, slug: post.slug }); });
    return () => { still = false; };
  }, [post]);

  // The address can point at a part of the text, which was not there yet when the page opened.
  useEffect(() => {
    if (text && location.hash) document.getElementById(location.hash.slice(1))?.scrollIntoView();
  }, [text]);

  if (!post) return <NotFound />;

  // Links to other posts stay in the site instead of loading it again.
  const follow = (event: MouseEvent) => {
    const href = (event.target as Element).closest("a")?.getAttribute("href");
    if (!href?.startsWith("/") || href.includes("#") || event.ctrlKey || event.metaKey || event.shiftKey || event.button) return;
    event.preventDefault();
    navigate(href);
  };

  return (
    <article className="wrap post" lang="en" dir="ltr">
      <header className="post-header">
        <p className="kind"><Link to="/blog/">Blog</Link> / {post.group}</p>
        <h1>{post.title}</h1>
        <p className="intro">{post.description}</p>
        <p className="by"><Logo />OddSnap<span>{dateText(post.updated)}</span><span>{post.minutes} min read</span></p>
      </header>
      {text?.slug === post.slug && <div className="post-text" onClick={follow} dangerouslySetInnerHTML={{ __html: text.html }} />}
      <aside className="post-get on-blue">
        <div>
          <h2>OddSnap is free and open source</h2>
          <p>Screenshots, scrolling captures, recordings, and text from your screen, on Windows, Mac, and Linux.</p>
        </div>
        <Link to="/downloads/" className="button primary"><DownloadIcon />Download</Link>
      </aside>
      <section className="post-next">
        <h2>Read next</h2>
        <div className="posts">{nextTo(post).map((item) => <PostCard key={item.slug} post={item} />)}</div>
      </section>
    </article>
  );
}
