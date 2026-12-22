import { PlaybackButton, usePlayback } from "./Playback";
import { featureText, type Feature } from "../data/features";

const base = import.meta.env.BASE_URL + "assets/site/";

export default function FeaturePicture({ feature }: { feature: Feature }) {
  const { playing, toggle } = usePlayback();
  const title = featureText(feature, "t");
  const file = feature.animated && !playing ? `${feature.id}-still` : feature.id;

  return (
    <div className="picture">
      <img src={`${base}${file}.webp`} alt={title} width={1200} height={800} loading="lazy" decoding="async" />
      {feature.animated && <PlaybackButton playing={playing} toggle={toggle} about={title} />}
    </div>
  );
}
