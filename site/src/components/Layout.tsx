import { useEffect } from "react";
import { Outlet, Link, useLocation } from "react-router";
import SiteNav from "./SiteNav";
import { addressIn, language, languages, t, type Key } from "../i18n";

const titles: Record<string, Key> = { "/downloads": "nav.downloads", "/donate": "nav.donate", "/privacy": "foot.privacy" };

export default function Layout() {
  const location = useLocation();

  useEffect(() => {
    const title = titles[location.pathname];
    document.title = title ? `${t(title)} - OddSnap` : t("meta.title");
  }, [location.pathname]);

  return (
    <div className="relative min-h-screen flex flex-col bg-transparent text-[#0D0D0D]">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[100] focus:border-2 focus:border-[#0D0D0D] focus:bg-[#FFFFFF] focus:px-4 focus:py-2 focus:text-[14px] focus:text-[#0D0D0D]"
      >
        {t("nav.skip")}
      </a>
      <SiteNav />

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
          <span>{t("foot.license")}</span>
          <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
            <a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer" className="underline-offset-4 hover:underline">github</a>
            <a href="https://ko-fi.com/jasperdevs" target="_blank" rel="noopener noreferrer" className="underline-offset-4 hover:underline">ko-fi</a>
            <a href="https://github.com/jasperdevs/odd-snap/releases" target="_blank" rel="noopener noreferrer" className="underline-offset-4 hover:underline">{t("foot.changelog")}</a>
            <Link to="/downloads" className="underline-offset-4 hover:underline">{t("nav.downloads")}</Link>
            <Link to="/privacy" className="underline-offset-4 hover:underline">{t("foot.privacy")}</Link>
            <select
              aria-label={t("nav.language")}
              value={language}
              onChange={(e) => window.location.assign(addressIn(e.target.value))}
              className="h-8 border-2 border-[#0D0D0D] bg-white px-2 text-[#0D0D0D]"
            >
              {languages.map((item) => (
                <option key={item.code} value={item.code} lang={item.code}>{item.name}</option>
              ))}
            </select>
          </div>
        </div>
      </footer>
    </div>
  );
}
