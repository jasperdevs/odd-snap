import FeaturePicture from "./FeaturePicture";
import { featureText, features } from "../data/features";
import { language, languages, t, type Key } from "../i18n";

// Counted in the app: its actions with a shortcut, the buttons of a preview, the backgrounds, the sounds, and where it uploads to.
const amounts: [number, Key][] = [
  [34, "yours.shortcuts"], [16, "f.buttons.t"], [30, "yours.backgrounds"], [8, "yours.sounds"], [21, "yours.uploads"], [languages.length, "yours.languages"],
];

/** What you can change about it. */
export default function Yours() {
  return (
    <section className="wrap section yours">
      <h2>{t("g.yours")}</h2>
      <p className="lead">{t("yours.d")}</p>
      <dl className="amounts">
        {amounts.map(([amount, name]) => <div key={name}><dt>{t(name)}</dt><dd>{amount.toLocaleString(language)}</dd></div>)}
      </dl>
      <div className="cards">
        {["tools", "buttons", "your-background", "sounds"].map((id) => (
          <article key={id}>
            <FeaturePicture feature={features[id]} />
            <div>
              <h3>{featureText(features[id], "t")}</h3>
              <p>{featureText(features[id], "d")}</p>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
