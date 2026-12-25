import { useEffect, useRef, useState } from "react";
import { Link, NavLink, Outlet, useLocation } from "react-router";
import { DiscordIcon, GitHubIcon } from "./Icons";
import Logo, { Name } from "./Logo";
import { useStarCount } from "../hooks/useStarCount";
import { addressIn, blog, language, languages, start, t, type Key } from "../i18n";

const titles: Record<string, Key> = { "/downloads": "nav.downloads", "/blog": "nav.blog", "/donate": "nav.donate", "/privacy": "foot.privacy" };
const repo = "https://github.com/jasperdevs/odd-snap";
const discord = "https://discord.gg/SbqR2C2wBC";

function Brand() {
  return (
    <Link to="/" className="brand" aria-label={t("nav.home")}>
      <Logo />
      <Name />
    </Link>
  );
}

export default function Layout() {
  const pathname = useLocation().pathname.replace(/(.)\/$/, "$1");
  const stars = useStarCount();
  const main = useRef<HTMLElement>(null);
  const [scrolled, setScrolled] = useState(window.scrollY > 8);

  useEffect(() => {
    const look = () => setScrolled(window.scrollY > 8);
    window.addEventListener("scroll", look, { passive: true });
    return () => window.removeEventListener("scroll", look);
  }, []);

  useEffect(() => {
    if (pathname.startsWith("/blog/")) return; // a post has its own
    const title = titles[pathname];
    document.title = pathname === "/" ? t("meta.title") : `${title ? t(title) : "404"} - OddSnap`;
  }, [pathname]);

  return (
    <>
      <button type="button" className="skip" onClick={() => main.current?.focus()}>{t("nav.skip")}</button>

      {/* The home page starts with blue that goes all the way up. */}
      <header className={`nav ${pathname === "/" ? "over" : ""} ${scrolled ? "scrolled" : ""}`}>
        <div className="wrap">
          <Brand />
          <nav aria-label={t("nav.primary")}>
            <NavLink to="/downloads/">{t("nav.downloads")}</NavLink>
            <NavLink to="/donate/">{t("nav.donate")}</NavLink>
            <a href={discord} target="_blank" rel="noopener noreferrer" aria-label="Discord"><DiscordIcon /></a>
            <a href={repo} target="_blank" rel="noopener noreferrer" aria-label={`${t("nav.stars")}: ${stars.toLocaleString(language)}`}>
              <GitHubIcon />
              <span>{stars.toLocaleString(language)}</span>
            </a>
          </nav>
        </div>
      </header>

      <main ref={main} tabIndex={-1}>
        <Outlet />
      </main>

      <footer className="footer">
        <div className="wrap">
          <div>
            <Brand />
            <span>{t("foot.license")}</span>
          </div>
          <div>
            <a href={repo} target="_blank" rel="noopener noreferrer">GitHub</a>
            <a href={discord} target="_blank" rel="noopener noreferrer">Discord</a>
            {start === "/" ? <Link to="/blog/">{t("nav.blog")}</Link> : <a href={blog}>{t("nav.blog")}</a>}
            <a href={`${repo}/releases`} target="_blank" rel="noopener noreferrer">{t("foot.changelog")}</a>
            <Link to="/privacy/">{t("foot.privacy")}</Link>
            {!/^\/blog(\/|$)/.test(pathname) && (
              <select aria-label={t("nav.language")} value={language} onChange={(e) => window.location.assign(addressIn(e.target.value))}>
                {languages.map((item) => <option key={item.code} value={item.code} lang={item.code}>{item.name}</option>)}
              </select>
            )}
          </div>
        </div>
      </footer>
    </>
  );
}
