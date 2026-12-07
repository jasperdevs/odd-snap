import { PageHeader } from "../components/Page";

function KofiLogo() {
  return (
    <img
      src={import.meta.env.BASE_URL + "assets/site/kofi-logo.webp"}
      alt="ko-fi"
      className="h-10 w-10 shrink-0 object-contain"
    />
  );
}

function PayPalLogo() {
  return (
    <svg viewBox="0 0 24 24" className="h-10 w-10 shrink-0" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
      <path
        fill="#003087"
        d="M7.076 21.337H2.47a.641.641 0 0 1-.633-.74L4.944 1.5a.77.77 0 0 1 .76-.648h7.542c3.944 0 6.698 1.94 6.698 5.37 0 4.723-3.57 7.123-8.223 7.123H8.058L7.076 21.337z"
      />
      <path
        fill="#0070E0"
        d="M18.974 6.222c-.01.073-.022.148-.036.225-1.273 6.534-5.632 8.796-11.2 8.796H4.867c-.681 0-1.256.494-1.362 1.166l-1.449 9.19-.41 2.6a.641.641 0 0 0 .633.74h5.003a.77.77 0 0 0 .76-.648l.031-.164.942-5.977.061-.33a.77.77 0 0 1 .76-.649h.478c4.067 0 7.251-1.652 8.181-6.431.389-1.995.188-3.66-.84-4.83a4.003 4.003 0 0 0-1.145-.885c-.121-.065-.25-.125-.384-.18"
        transform="translate(0.5 -3)"
      />
    </svg>
  );
}

function GitHubLogo() {
  return (
    <svg viewBox="0 0 32 32" className="h-10 w-10 shrink-0" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
      <path
        fill="#000000"
        transform="translate(4 4)"
        d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"
      />
    </svg>
  );
}

const options = [
  {
    title: "ko-fi",
    description: "buy me a coffee to support development.",
    url: "https://ko-fi.com/T6T71X9ZAM",
    buttonText: "open ko-fi",
    logo: <KofiLogo />,
  },
  {
    title: "paypal",
    description: "send a one-time donation via paypal.",
    url: "https://www.paypal.com/paypalme/9KGFX",
    buttonText: "open paypal",
    logo: <PayPalLogo />,
  },
  {
    title: "github star",
    description: "star the repo to help others find oddsnap.",
    url: "https://github.com/jasperdevs/odd-snap",
    buttonText: "open github",
    logo: <GitHubLogo />,
  },
];

export default function Donate() {
  return (
    <div>
      <PageHeader title="donate">oddsnap is free and always will be. if it saves you time, you can help keep it going.</PageHeader>

      <ul className="grid gap-8 py-12 md:grid-cols-3">
        {options.map((option) => (
          <li key={option.title} className="pixel-card flex flex-col bg-white p-6">
            {option.logo}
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
