import { useState } from "react";
import { PauseIcon, PlayIcon } from "./Icons";
import { t } from "../i18n";

/** Animations play by themselves, except for people who asked their system for less motion. */
export function usePlayback() {
  const [playing, setPlaying] = useState(() => !window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  return { playing, toggle: () => setPlaying((now) => !now) };
}

export function PlaybackButton({ playing, toggle, about }: { playing: boolean; toggle: () => void; about: string }) {
  const label = t(playing ? "s.pause" : "s.play");
  return (
    <button type="button" className="playback" onClick={toggle} aria-label={`${label}: ${about}`} title={label}>
      {playing ? <PauseIcon /> : <PlayIcon />}
    </button>
  );
}
