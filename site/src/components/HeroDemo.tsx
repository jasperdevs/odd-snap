import { PlaybackButton, usePlayback } from "./Playback";
import { t } from "../i18n";

const base = import.meta.env.BASE_URL + "assets/site/";

/** Takes a screenshot of part of a window, over and over. The window and the preview are pictures of the real thing. */
export default function HeroDemo() {
  const { playing, toggle } = usePlayback();
  const about = t("f.select.t");

  return (
    <div className={`desktop ${playing ? "" : "paused"}`} style={{ backgroundImage: `url(${base}wallpaper.webp)` }} dir="ltr">
      <div className="desktop-screen" role="img" aria-label={about}>
        <div className="desktop-window">
          <img src={base + "hero-window.webp"} alt="" width={1600} height={1020} />
          <span className="desktop-selection" />
          <span className="desktop-flash" />
          <svg className="desktop-cursor" viewBox="0 0 14 21" aria-hidden="true">
            <path d="M1 1v16l3.800-3.600 2.500 5.900 2.500-1.100-2.500-5.700h5.200z" fill="#fff" stroke="#000" strokeWidth="1.200" strokeLinejoin="round" />
          </svg>
        </div>
        <img className="desktop-preview" src={base + "hero-preview.webp"} alt="" width={900} height={711} />
      </div>
      <PlaybackButton playing={playing} toggle={toggle} about={about} />
    </div>
  );
}
