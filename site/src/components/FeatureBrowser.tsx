import { useState } from "react";
import FeaturePicture from "./FeaturePicture";
import { featureGroups, featureText } from "../data/features";
import { t } from "../i18n";

/** Every feature: pick a group, then a feature, and see it. */
export default function FeatureBrowser() {
  const [group, setGroup] = useState(featureGroups[0]);
  const [feature, setFeature] = useState(group.features[0]);

  return (
    <div className="browser">
      <div className="groups" role="group" aria-label={t("s.label")}>
        {featureGroups.map((item) => (
          <button
            key={item.name}
            type="button"
            aria-pressed={item === group}
            onClick={() => {
              setGroup(item);
              setFeature(item.features[0]);
            }}
          >
            {t(item.name)}
          </button>
        ))}
      </div>
      <ul key={group.name} className="feature-list" aria-label={t(group.name)}>
        {group.features.map((item) => (
          <li key={item.id}>
            <button type="button" aria-pressed={item === feature} onClick={() => setFeature(item)}>{featureText(item, "t")}</button>
          </li>
        ))}
      </ul>
      <div className="feature-shown" key={feature.id}>
        <FeaturePicture feature={feature} />
        <div aria-live="polite">
          <h3>{featureText(feature, "t")}</h3>
          <p>{featureText(feature, "d")}</p>
        </div>
      </div>
    </div>
  );
}
