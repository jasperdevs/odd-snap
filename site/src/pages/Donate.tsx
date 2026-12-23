import { PageHeader } from "../components/Page";
import { GitHubIcon } from "../components/Icons";
import { t } from "../i18n";

// The official logos, as each company gives them out.
const logo = (file: string) => <img src={`${import.meta.env.BASE_URL}assets/site/brand-${file}`} alt="" />;

const options = [
  { title: () => "Ko-fi", logo: logo("kofi.png"), description: "dn.kofi.d", url: "https://ko-fi.com/T6T71X9ZAM", button: "dn.kofi.b" },
  { title: () => "PayPal", logo: logo("paypal.svg"), description: "dn.paypal.d", url: "https://www.paypal.com/paypalme/9KGFX", button: "dn.paypal.b" },
  { title: () => t("dn.star.t"), logo: <GitHubIcon />, description: "dn.star.d", url: "https://github.com/jasperdevs/odd-snap", button: "dn.star.b" },
] as const;

export default function Donate() {
  return (
    <div className="wrap">
      <PageHeader pattern="donate" title={t("nav.donate")}>{t("dn.intro")}</PageHeader>
      <ul className="rows">
        {options.map((option) => (
          <li key={option.url}>
            <span className="row-logo" aria-hidden="true">{option.logo}</span>
            <div>
              <h2>{option.title()}</h2>
              <p>{t(option.description)}</p>
            </div>
            <a href={option.url} target="_blank" rel="noopener noreferrer" className="button">{t(option.button)}</a>
          </li>
        ))}
      </ul>
    </div>
  );
}
