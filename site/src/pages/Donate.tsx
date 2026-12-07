import { PageHeader } from "../components/Page";
import { GitHubIcon, KofiIcon, PayPalIcon } from "../components/PixelIcons";

const options = [
  {
    title: "ko-fi",
    description: "buy me a coffee to support development.",
    url: "https://ko-fi.com/T6T71X9ZAM",
    buttonText: "open ko-fi",
    logo: <KofiIcon />,
  },
  {
    title: "paypal",
    description: "send a one-time donation via paypal.",
    url: "https://www.paypal.com/paypalme/9KGFX",
    buttonText: "open paypal",
    logo: <PayPalIcon />,
  },
  {
    title: "github star",
    description: "star the repo to help others find oddsnap.",
    url: "https://github.com/jasperdevs/odd-snap",
    buttonText: "open github",
    logo: <GitHubIcon size={48} />,
  },
];

export default function Donate() {
  return (
    <div>
      <PageHeader title="donate">oddsnap is free and always will be. if it saves you time, you can help keep it going.</PageHeader>

      <ul className="grid gap-8 py-12 md:grid-cols-3">
        {options.map((option) => (
          <li key={option.title} className="pixel-card flex flex-col bg-white p-6">
            <div className="flex h-12 items-center">{option.logo}</div>
            <h2 className="font-pixel mt-4 text-[22px]">{option.title}</h2>
            <p className="mt-1 mb-6 flex-1 text-[16px] leading-relaxed text-[#0D0D0D]/75">{option.description}</p>
            <a href={option.url} target="_blank" rel="noopener noreferrer" className="pixel-btn pixel-btn-sm self-start bg-white">
              {option.buttonText}
            </a>
          </li>
        ))}
      </ul>
    </div>
  );
}
