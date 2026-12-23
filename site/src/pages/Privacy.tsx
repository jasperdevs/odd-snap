import { PageHeader } from "../components/Page";
import { language, linked, t, type Key } from "../i18n";

const updatedAt = new Date(2026, 11, 23);

// Each section's paragraphs. The third-party one has a list in the middle, and the contact one a link.
const sections: [Key, Key[]][] = [
  ["pv.collect.t", ["pv.collect.1", "pv.collect.2"]],
  ["pv.files.t", ["pv.files.1", "pv.files.2"]],
  ["pv.secrets.t", ["pv.secrets.1", "pv.secrets.2"]],
  ["pv.cloud.t", ["pv.cloud.1", "pv.cloud.2"]],
  ["pv.ocr.t", ["pv.ocr.1", "pv.ocr.2"]],
  ["pv.updates.t", ["pv.updates.1"]],
];

const thirdPartyServices: Key[] = ["pv.third.s1", "pv.third.s8", "pv.third.s9", "pv.third.s2", "pv.third.s3", "pv.third.s4", "pv.third.s5", "pv.third.s6", "pv.third.s7"];

const closing: [Key, Key][] = [
  ["pv.children.t", "pv.children.1"],
  ["pv.changes.t", "pv.changes.1"],
];

export default function Privacy() {
  const [beforeLink, link, afterLink] = linked("pv.contact.1");

  return (
    <div className="wrap prose">
      <PageHeader pattern="privacy" title={t("foot.privacy")}>{t("pv.intro")}</PageHeader>

      <p className="quiet">
        {t("pv.updated", { date: updatedAt.toLocaleDateString(language, { year: "numeric", month: "long", day: "numeric" }) })}
      </p>

      {sections.map(([title, paragraphs]) => (
        <section key={title}>
          <h2>{t(title)}</h2>
          {paragraphs.map((paragraph) => (
            <p key={paragraph}>{t(paragraph)}</p>
          ))}
        </section>
      ))}

      <section>
        <h2>{t("pv.third.t")}</h2>
        <p>{t("pv.third.1")}</p>
        <ul>
          {thirdPartyServices.map((service) => (
            <li key={service}>{t(service)}</li>
          ))}
        </ul>
        <p>{t("pv.third.2")}</p>
      </section>

      {closing.map(([title, paragraph]) => (
        <section key={title}>
          <h2>{t(title)}</h2>
          <p>{t(paragraph)}</p>
        </section>
      ))}

      <section>
        <h2>{t("pv.contact.t")}</h2>
        <p>
          {beforeLink}
          <a
            href="https://github.com/jasperdevs/odd-snap"
            target="_blank"
            rel="noopener noreferrer"
          >
            {link}
          </a>
          {afterLink}
        </p>
      </section>
    </div>
  );
}
