import { PlaybackButton, usePlayback } from "./Playback";
import { featureText, type Feature } from "../data/features";

const base = import.meta.env.BASE_URL + "assets/site/";
type Props = { feature: Feature; playback?: ReturnType<typeof usePlayback>; onLoad?: () => void };

export default function FeaturePicture({ feature, playback, onLoad }: Props) {
  const own = usePlayback();
  const { playing, toggle } = playback ?? own;
  const title = featureText(feature, "t");
  const file = feature.ms && !playing ? `${feature.id}-still` : feature.id;

  return (
    <div className="picture">
      <img src={`${base}${file}.webp`} alt={title} width={1200} height={800} loading="lazy" decoding="async" onLoad={onLoad} />
      {(feature.ms || playback) && <PlaybackButton playing={playing} toggle={toggle} about={title} />}
    </div>
  );
}
