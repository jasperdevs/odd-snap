import { here } from "../data/systems";
import { t } from "../i18n";

const onMac = here === "Mac";

const Keys = ({ keys }: { keys: string[] }) => <span className="keys" dir="ltr">{keys.map((key) => <kbd key={key}>{key}</kbd>)}</span>;

/** How the app works, in three steps. */
export default function HowTo() {
  return (
    <ol className="how-to">
      <li><Keys keys={onMac ? ["⌥", "⇧", "S"] : ["Alt", "Shift", "S"]} />{t("h.1")}</li>
      <li><span className="keys"><i /></span>{t("h.2")}</li>
      <li><Keys keys={onMac ? ["⌘", "V"] : ["Ctrl", "V"]} />{t("h.3")}</li>
    </ol>
  );
}
