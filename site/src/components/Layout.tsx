import { useEffect } from "react";
import { Outlet, Link, useLocation } from "react-router";
import GitHubIcon from "./GitHubIcon";
import { useStarCount } from "../hooks/useStarCount";

const navLinks = [
  { to: "/downloads", label: "downloads" },
  { to: "/donate", label: "donate" },
];

const titles: Record<string, string> = { "/downloads": "Downloads", "/donate": "Donate", "/privacy": "Privacy" };

export default function Layout() {
  const stars = useStarCount();
  const location = useLocation();

  useEffect(() => {
    const title = titles[location.pathname];
    document.title = title ? `${title} - OddSnap` : "OddSnap - a free screenshot tool for Windows";
  }, [location.pathname]);

  return (
    <div className="relative min-h-screen flex flex-col bg-transparent text-[#0D0D0D]">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[100] focus:border-2 focus:border-[#0D0D0D] focus:bg-[#FFFFFF] focus:px-4 focus:py-2 focus:text-[14px] focus:text-[#0D0D0D]"
      >
        skip to content
      </a>
      <header
        className="sticky top-0 z-50 border-b-2 border-[#0D0D0D] bg-white"
        style={{ paddingTop: "env(safe-area-inset-top)" }}
      >
        <div className="mx-auto flex h-14 max-w-[1080px] items-center justify-between gap-4 px-6">
          <Link to="/" className="font-pixel flex shrink-0 items-center gap-2 text-[18px]" aria-label="oddsnap home">
            <img src={import.meta.env.BASE_URL + "assets/site/oddsnap-square.png"} alt="" width={24} height={24} className="h-6 w-6" />
            oddsnap
          </Link>
          <nav className="font-pixel flex min-w-0 items-center gap-4 overflow-x-auto sm:gap-5 no-scrollbar text-[16px]" aria-label="Primary navigation">
            {navLinks.map((link) => (
              <Link
                key={link.to}
                to={link.to}
                aria-current={location.pathname === link.to ? "page" : undefined}
                className={`shrink-0 underline-offset-4 hover:underline ${location.pathname === link.to ? "underline" : ""}`}
              >
                {link.label}
              </Link>
            ))}
            <a
              href="https://github.com/jasperdevs/odd-snap"
              target="_blank"
              rel="noopener noreferrer"
              aria-label="oddsnap on github, star count"
              className="flex shrink-0 items-center gap-1.5 underline-offset-4 hover:underline"
            >
              <GitHubIcon />
              {stars !== null ? stars.toLocaleString() : "github"}
            </a>
          </nav>
        </div>
      </header>

      <main
        id="main-content"
        className="flex-1 mx-auto w-full max-w-[1080px] px-6"
        style={{
          paddingLeft: "max(1.5rem, env(safe-area-inset-left))",
          paddingRight: "max(1.5rem, env(safe-area-inset-right))",
        }}
      >
        <Outlet />
      </main>

      <footer
        className="mt-14 border-t-2 border-[#0D0D0D] bg-white"
        style={{ paddingBottom: "env(safe-area-inset-bottom)" }}
      >
        <div className="mx-auto max-w-[1080px] px-6 py-6 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3 text-[15px] text-[#0D0D0D]/70">
          <span>oddsnap is open source under gpl-3.0.</span>
          <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
            <a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer" className="underline-offset-4 hover:underline">github</a>
            <a href="https://ko-fi.com/jasperdevs" target="_blank" rel="noopener noreferrer" className="underline-offset-4 hover:underline">ko-fi</a>
            <a href="https://github.com/jasperdevs/odd-snap/releases" target="_blank" rel="noopener noreferrer" className="underline-offset-4 hover:underline">changelog</a>
            <Link to="/downloads" className="underline-offset-4 hover:underline">downloads</Link>
            <Link to="/privacy" className="underline-offset-4 hover:underline">privacy</Link>
          </div>
        </div>
      </footer>
    </div>
  );
}
