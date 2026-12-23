import { Link } from "react-router";
import { PageHeader } from "../components/Page";
import { t } from "../i18n";

export default function NotFound() {
  return (
    <div className="wrap">
      <PageHeader pattern="missing" title="404" action={<Link to="/" className="button">{t("nf.back")}</Link>}>{t("nf.text")}</PageHeader>
    </div>
  );
}
