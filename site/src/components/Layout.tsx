import { useEffect, useRef, useState } from "react";
import { Link, NavLink, Outlet, useLocation } from "react-router";
import { GitHubIcon } from "./Icons";
import { useStarCount } from "../hooks/useStarCount";
import { addressIn, language, languages, t, type Key } from "../i18n";

const titles: Record<string, Key> = { "/downloads": "nav.downloads", "/donate": "nav.donate", "/privacy": "foot.privacy" };
const repo = "https://github.com/jasperdevs/odd-snap";

function Brand() {
  return (
    <Link to="/" className="brand" aria-label={t("nav.home")}>
      <img src={import.meta.env.BASE_URL + "assets/site/icon-192.png"} alt="" width={28} height={28} />
      <span>OddSnap</span>
    </Link>
  );
}

export default function Layout() {
  const { pathname } = useLocation();
  const stars = useStarCount();
  const main = useRef<HTMLElement>(null);
  const [scrolled, setScrolled] = useState(window.scrollY > 8);

  useEffect(() => {
    const look = () => setScrolled(window.scrollY > 8);
    window.addEventListener("scroll", look, { passive: true });
    return () => window.removeEventListener("scroll", look);
  }, []);

  useEffect(() => {
    const title = titles[pathname];
    document.title = title ? `${t(title)} - OddSnap` : t("meta.title");
  }, [pathname]);

  return (
    <>
      {/* A button, because the page's address already uses the part after #. */}
      <button type="button" className="skip" onClick={() => main.current?.focus()}>{t("nav.skip")}</button>

      {/* The home page starts with a sky that goes all the way up. */}
      <header className={`nav ${pathname === "/" ? "over" : ""} ${scrolled ? "scrolled" : ""}`}>
        <div className="wrap">
          <Brand />
          <nav aria-label={t("nav.primary")}>
            <NavLink to="/downloads">{t("nav.downloads")}</NavLink>
            <NavLink to="/donate">{t("nav.donate")}</NavLink>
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
            <a href={`${repo}/releases`} target="_blank" rel="noopener noreferrer">{t("foot.changelog")}</a>
            <Link to="/privacy">{t("foot.privacy")}</Link>
            <select aria-label={t("nav.language")} value={language} onChange={(e) => window.location.assign(addressIn(e.target.value))}>
              {languages.map((item) => <option key={item.code} value={item.code} lang={item.code}>{item.name}</option>)}
            </select>
          </div>
        </div>
      </footer>
    </>
  );
}
