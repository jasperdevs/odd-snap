import type { AnimationEvent, ReactNode } from "react";
import { t } from "../i18n";

const BUTTONS = ["keep", "pin", "close", "ai", "share", "save"];

/**
 * The preview the app shows after a screenshot: only the picture, in the corner of the screen. Pointing at it shows its
 * buttons and keeps it open. Both the demo's screenshot and a visitor's own use this one.
 */
export default function Toast({ kind, onGone, children }: { kind: "demo" | "taken"; onGone?: () => void; children: ReactNode }) {
  const ended = (e: AnimationEvent) => {
    if (e.animationName === "toast-out") onGone?.();
  };
  return (
    <div className="toast-place" aria-hidden="true">
      <div className="toast-corner">
        <div className={`toast ${kind}`} onAnimationEnd={ended}>
          {children}
          {BUTTONS.map((name) => <span key={name} className={`toast-button ${name}`} />)}
        </div>
        <span className="toast-tip" dir="auto">{t("s.buttons")}</span>
      </div>
    </div>
  );
}
