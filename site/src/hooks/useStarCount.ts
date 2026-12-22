import { useState, useEffect } from "react";

/** Shown until GitHub answers, which it does only so often per hour. */
const LAST_KNOWN = 163;

export function useStarCount() {
  const [stars, setStars] = useState(LAST_KNOWN);

  useEffect(() => {
    fetch("https://api.github.com/repos/jasperdevs/odd-snap")
      .then((res) => res.json())
      .then((data) => {
        if (typeof data.stargazers_count === "number") setStars(data.stargazers_count);
      })
      .catch(() => {});
  }, []);

  return stars;
}
