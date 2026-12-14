import { useEffect, useState } from "react";
import { Link, useLocation } from "react-router";
import { useStarCount } from "../hooks/useStarCount";
import { Logo } from "./HeroLogo";
import { GitHubIcon, Pixels } from "./PixelIcons";
import { dawn, dissolve, fade } from "./sky";
import { t, type Key } from "../i18n";

const links: { to: string; label: Key }[] = [
  { to: "/downloads", label: "nav.downloads" },
  { to: "/donate", label: "nav.donate" },
];

const LAST = dawn.length - 2;
const DAY = 6; // from here on the sky is too light for white text
// At night it is the same color as the sky below it, so there is nothing to dissolve into.
// Once the sky is gone it ends in the white of the page, and that fades out over whatever scrolls by.
const skies = [
  { height: 48, background: dawn[0] },
  ...dawn.slice(1, LAST).map((color, i) => dissolve([{ color, rows: 9 }, { color: dawn[i + 2], rows: 1 }])),
  dissolve([{ color: dawn[LAST], rows: 8 }, { color: dawn[LAST + 1], rows: 1 }, { color: "#ffffff", rows: 1 }], true),
];
const whiteFade = { ...fade("#ffffff", 8), top: skies[LAST].height };

const cloud = [
  "....wwww......",
  "..wwwwwwwww...",
  ".wwwwwwwwwwww.",
  "ssssssssssssss",
];

/** How far the night at the top of the page has been scrolled away, in steps. */
function useTimeOfDay(page: string) {
  const [time, setTime] = useState(0);
  useEffect(() => {
    const update = () => {
      const night = document.querySelector<HTMLElement>("[data-sky]")?.offsetHeight || 1; // 0 until it is laid out
      setTime(Math.min(LAST, Math.max(0, Math.floor((window.scrollY / night) * (LAST + 1)))));
    };
    update();
    window.addEventListener("scroll", update, { passive: true });
    window.addEventListener("resize", update);
    return () => {
      window.removeEventListener("scroll", update);
      window.removeEventListener("resize", update);
    };
  }, [page]);
  return time;
}

/** A piece of sky that follows along. It is night at the top of a page, and morning further down. */
export default function SiteNav() {
  const stars = useStarCount();
  const { pathname } = useLocation();
  const time = useTimeOfDay(pathname);
  const day = time >= DAY;
  const item = `flex h-8 items-center whitespace-nowrap px-2.5 max-[420px]:px-1.5 max-[420px]:text-[15px] sm:px-3.5 ${
    day
      ? "hover:bg-white/70 aria-[current=page]:bg-[#081536] aria-[current=page]:text-white"
      : "hover:bg-white/15 aria-[current=page]:bg-white aria-[current=page]:text-[#081536]"
  }`;

  return (
    <header className={`sticky top-0 z-50 ${day ? "text-[#081536]" : "text-white"}`}>
      <div className="pointer-events-none absolute inset-x-0 top-0 overflow-hidden" style={skies[time]} aria-hidden="true">
        {day && [0, 1, 2].map((i) => (
          <span key={i} className="nav-cloud" style={{ top: [8, 20, 4][i], animationDelay: `${-25 * i - 12}s` }}>
            <Pixels rows={cloud} colors={{ w: "#ffffff", s: "#e3edfd" }} size={56} />
          </span>
        ))}
      </div>
      {time === LAST && <div className="pointer-events-none absolute inset-x-0" style={whiteFade} aria-hidden="true" />}
      <div className="font-pixel relative mx-auto flex h-12 max-w-[1080px] items-center justify-between gap-2 px-6 text-[16px] sm:text-[17px]">
        <Link to="/" className="flex shrink-0 items-center gap-2.5 text-[20px]" aria-label={t("nav.home")}>
          <Logo dark={day} />
          <span className="max-[400px]:hidden">oddsnap</span>
        </Link>
        <nav className="-mr-2.5 flex items-center gap-1 sm:-mr-3.5" aria-label={t("nav.primary")}>
          {links.map((link) => (
            <Link key={link.to} to={link.to} aria-current={pathname === link.to ? "page" : undefined} className={item}>
              {t(link.label)}
            </Link>
          ))}
          <a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer" aria-label={t("nav.stars")} className={`${item} gap-2`}>
            <GitHubIcon />
            {stars !== null ? stars.toLocaleString() : "github"}
          </a>
        </nav>
      </div>
    </header>
  );
}
