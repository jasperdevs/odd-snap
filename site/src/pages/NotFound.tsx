import { Link } from "react-router";
import { PageHeader } from "../components/Page";
import { t } from "../i18n";

export default function NotFound() {
  return (
    <div>
      <PageHeader title="404">{t("nf.text")}</PageHeader>
      <Link to="/" className="pixel-btn my-12 bg-white">{t("nf.back")}</Link>
    </div>
  );
}
