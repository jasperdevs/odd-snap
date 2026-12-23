import { useState, useEffect } from "react";
import numbers from "../data/numbers.json";

/** The saved number is shown until GitHub answers, which it does only so often per hour. */
export function useStarCount() {
  const [stars, setStars] = useState(numbers.stars);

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
