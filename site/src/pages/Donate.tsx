import type { ReactNode } from "react";
import { PageHeader } from "../components/Page";
import { GitHubIcon, KofiIcon, PayPalIcon } from "../components/PixelIcons";
import { t, type Key } from "../i18n";

const options: { title: Key | "ko-fi" | "paypal"; description: Key; url: string; buttonText: Key; logo: ReactNode }[] = [
  {
    title: "ko-fi",
    description: "dn.kofi.d",
    url: "https://ko-fi.com/T6T71X9ZAM",
    buttonText: "dn.kofi.b",
    logo: <KofiIcon />,
  },
  {
    title: "paypal",
    description: "dn.paypal.d",
    url: "https://www.paypal.com/paypalme/9KGFX",
    buttonText: "dn.paypal.b",
    logo: <PayPalIcon />,
  },
  {
    title: "dn.star.t",
    description: "dn.star.d",
    url: "https://github.com/jasperdevs/odd-snap",
    buttonText: "dn.star.b",
    logo: <GitHubIcon size={48} />,
  },
];

export default function Donate() {
  return (
    <div>
      <PageHeader title={t("nav.donate")}>{t("dn.intro")}</PageHeader>

      <ul className="grid gap-8 py-12 md:grid-cols-3">
        {options.map((option) => (
          <li key={option.title} className="pixel-card flex flex-col bg-white p-6">
            <div className="flex h-12 items-center">{option.logo}</div>
            <h2 className="font-pixel mt-4 text-[22px]">{option.title === "ko-fi" || option.title === "paypal" ? option.title : t(option.title)}</h2>
            <p className="mt-1 mb-6 flex-1 text-[16px] leading-relaxed text-[#0D0D0D]/75">{t(option.description)}</p>
            <a href={option.url} target="_blank" rel="noopener noreferrer" className="pixel-btn pixel-btn-sm self-start bg-white">
              {t(option.buttonText)}
            </a>
          </li>
        ))}
      </ul>
    </div>
  );
}
