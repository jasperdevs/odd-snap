import { useState } from "react";
import { CopyCommand, PageHeader } from "../components/Page";
import ReleaseCard, { isForWindows } from "../components/ReleaseCard";
import { useReleases } from "../hooks/useReleases";
import { linked, t } from "../i18n";

const PAGE_SIZE = 5;

export default function Downloads() {
  const { releases, loading } = useReleases();
  const [shown, setShown] = useState(1);
  const forWindows = releases.filter((release) => release.assets.some(isForWindows));
  const [before, link, after] = linked("dl.failed");

  return (
    <div className="wrap">
      <PageHeader pattern="downloads" title={t("nav.downloads")}>{t("dl.intro")}</PageHeader>

      {loading ? (
        <div className="release waiting" aria-busy="true" />
      ) : forWindows.length === 0 ? (
        <p className="release">{before}<a href="https://github.com/jasperdevs/odd-snap/releases/latest">{link}</a>{after}</p>
      ) : (
        forWindows.slice(0, shown).map((release, i) => <ReleaseCard key={release.id} release={release} latest={i === 0} />)
      )}

      {forWindows.length > shown && (
        <button type="button" className="button" onClick={() => setShown((n) => n + PAGE_SIZE)}>{t(shown === 1 ? "dl.older" : "dl.more")}</button>
      )}

      <div className="commands">
        <CopyCommand label={t("dl.install")} command="winget install --id JasperDevs.OddSnap -e" />
        <CopyCommand label={t("dl.update")} command="winget upgrade --id JasperDevs.OddSnap -e" />
      </div>
    </div>
  );
}
