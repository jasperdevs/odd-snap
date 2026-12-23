import { useEffect, useRef, useState } from "react";
import FeaturePicture from "./FeaturePicture";
import { usePlayback } from "./Playback";
import { featureGroups, featureText, showFor, type Feature } from "../data/features";
import { t } from "../i18n";

const all = featureGroups.flatMap((group) => group.features);
const after = (feature: Feature) => all[(all.indexOf(feature) + 1) % all.length];

/** Every feature, one after another by itself. Picking a group or a feature goes on from there. */
export default function FeatureBrowser() {
  const [feature, setFeature] = useState(all[0]);
  const [loaded, setLoaded] = useState("");
  const [seen, setSeen] = useState(false);
  const playback = usePlayback();
  const shown = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const group = featureGroups.find((item) => item.features.includes(feature))!;

  // It only goes on while it can be seen.
  useEffect(() => {
    const watcher = new IntersectionObserver(([entry]) => setSeen(entry.isIntersecting), { threshold: 0.3 });
    watcher.observe(shown.current!);
    return () => watcher.disconnect();
  }, []);

  // On a small screen the list goes sideways, and follows along.
  useEffect(() => {
    const box = list.current!.getBoundingClientRect();
    const item = list.current!.querySelector("[aria-pressed=true]")!.getBoundingClientRect();
    list.current!.scrollBy({ left: item.left + item.width / 2 - box.left - box.width / 2, behavior: "smooth" });
  }, [feature]);

  const ready = () => {
    setLoaded(feature.id);
    if (playback.playing) new Image().src = `${import.meta.env.BASE_URL}assets/site/${after(feature).id}.webp`;
  };

  return (
    <div className="browser">
      <div className="groups" role="group" aria-label={t("s.label")}>
        {featureGroups.map((item) => (
          <button key={item.name} type="button" aria-pressed={item === group} onClick={() => setFeature(item.features[0])}>
            {t(item.name)}
          </button>
        ))}
      </div>
      <ul ref={list} key={group.name} className="feature-list" aria-label={t(group.name)}>
        {group.features.map((item) => (
          <li key={item.id}>
            <button type="button" aria-pressed={item === feature} onClick={() => setFeature(item)}>
              {featureText(item, "t")}
              {item === feature && playback.playing && loaded === item.id && (
                <span
                  className={`until-next ${seen ? "" : "waiting"}`}
                  style={{ animationDuration: `${showFor(item)}ms` }}
                  onAnimationEnd={() => setFeature(after(item))}
                />
              )}
            </button>
          </li>
        ))}
        <li className="and-more">{t("home.more")}</li>
      </ul>
      <div ref={shown} className="feature-shown">
        <FeaturePicture key={feature.id} feature={feature} playback={playback} onLoad={ready} />
        <div className="feature-texts" aria-live={playback.playing ? "off" : "polite"}>
          {all.map((item) => (
            <div key={item.id} className={item === feature ? "current" : undefined}>
              <h3>{featureText(item, "t")}</h3>
              <p>{featureText(item, "d")}</p>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
