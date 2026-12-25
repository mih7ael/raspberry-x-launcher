import { useState } from "react";
import { api } from "../api/client";
import { Button, Card, SettingRow } from "../components/Controls";
import { Icon } from "../components/Icon";
import { LogoMark, Wordmark } from "../components/Logo";
import { t } from "../i18n";
import { notify, notifyError } from "../store/actions";
import { setState, useStore } from "../store/store";

/** Same rows in the same order as About in Raspberry X Manager. */
export function AboutPage() {
  const version = useStore((s) => s.version);
  const update = useStore((s) => s.update);
  const dataDir = useStore((s) => s.dataDir);
  const [checking, setChecking] = useState(false);
  const open = (link: "website" | "discord" | "releases") => () => void api.openLink(link).catch(notifyError);

  const check = async () => {
    setChecking(true);
    try {
      const latest = await api.checkUpdateNow();
      setState({ update: latest });
      if (!latest) notify("success", t("Raspberry X Launcher is up to date."));
    } catch (e) {
      notifyError(e);
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="page page-settings">
      <div className="page-head">
        <h1>{t("About")}</h1>
      </div>
      <Card>
        <Wordmark className="about-word" />
        <SettingRow
          title={update ? t("Version {version} is out", { version: update }) : t("Version {version}", { version })}
          description={update ? t("You have version {version}.", { version }) : undefined}
        >
          {update ? (
            <Button variant="primary" onClick={open("releases")}>{t("Download update")}</Button>
          ) : (
            <Button disabled={checking} onClick={() => void check()}>{checking ? t("Checking…") : t("Check for updates")}</Button>
          )}
        </SettingRow>
        <SettingRow title={t("Website")} description="raspberryx.net">
          <button type="button" className="btn btn-secondary btn-square" aria-label={t("Open the website")} title={t("Open the website")} onClick={open("website")}>
            <LogoMark height={16} />
          </button>
        </SettingRow>
        <SettingRow title={t("Help and bug reports")} description={t("Our Discord server")}>
          <button type="button" className="btn btn-secondary btn-square" aria-label={t("Open Discord")} title={t("Open Discord")} onClick={open("discord")}>
            <Icon name="discord" size={18} />
          </button>
        </SettingRow>
        <SettingRow title="GitHub" description={t("All versions of Raspberry X Launcher")}>
          <button type="button" className="btn btn-secondary btn-square" aria-label={t("Open GitHub")} title={t("Open GitHub")} onClick={open("releases")}>
            <Icon name="github" size={18} />
          </button>
        </SettingRow>
        <SettingRow
          title={t("Privacy")}
          description={t("No account, no tracking. Raspberry X only goes online to download cover art and to check for updates, and you can turn both off.")}
        />
        <SettingRow title={t("Files")} description={dataDir}>
          <Button onClick={() => void api.openDataFolder().catch(notifyError)}>{t("Open data folder")}</Button>
        </SettingRow>
      </Card>
    </div>
  );
}
