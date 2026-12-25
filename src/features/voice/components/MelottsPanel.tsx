import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import { pickVoiceFile } from "../../../services/dialogs";
import { openExternal } from "../../../services/links";
import {
  MELOTTS_DOWNLOAD_URL,
  cancelMelottsDownload,
  downloadMelotts,
  installMelottsFrom,
  removeMelotts,
  setMelottsWanted,
  type MelottsStatus,
} from "../../../services/melotts";
import { useMelottsStore } from "../melottsStore";
import { useVoiceStore } from "../store";
import { MELOTTS_PROVIDER, SYSTEM_PROVIDER } from "../types";
import controls from "./controls.module.css";
import styles from "./MelottsPanel.module.css";

const BYTES_PER_MB = 1_000_000;
const toMb = (bytes: number) => Math.round(bytes / BYTES_PER_MB);

async function installPicked(dialogTitle: string): Promise<void> {
  const path = await pickVoiceFile(dialogTitle);
  if (path !== null) await installMelottsFrom(path);
}

async function removeVoice(): Promise<void> {
  const { settings, activateProvider } = useVoiceStore.getState();
  if (settings.activeProvider === MELOTTS_PROVIDER) {
    activateProvider(SYSTEM_PROVIDER, settings.providers[SYSTEM_PROVIDER]);
  }
  await removeMelotts();
}

function GetVoice({ status, run }: { status: Extract<MelottsStatus, { state: "missing" }>; run: RunAction }) {
  const { t } = useTranslation("voice");
  return (
    <>
      {status.problem && (
        <p className={styles.problem} role="alert">
          {t(`melotts.problems.${status.problem}`)}
        </p>
      )}
      <p className={controls.hint}>{t("melotts.missing")}</p>
      <div className={styles.buttons}>
        <Button variant="primary" onClick={() => run(downloadMelotts)}>
          {t("melotts.download")}
        </Button>
        <Button onClick={() => run(() => installPicked(t("melotts.pickTitle")))}>{t("melotts.pickFile")}</Button>
      </div>
      <div className={controls.hint}>
        {t("melotts.pickHint")}
        <ul className={styles.choices}>
          <li>{t("melotts.pickArchive")}</li>
          <li>{t("melotts.pickUnpacked")}</li>
        </ul>
      </div>
      <p className={controls.hint}>{t("melotts.slowHint")}</p>
      <div>
        <Button isSmall onClick={() => run(() => openExternal(MELOTTS_DOWNLOAD_URL))}>
          {t("melotts.openInBrowser")}
        </Button>
      </div>
    </>
  );
}

function Downloading({ status, run }: { status: Extract<MelottsStatus, { state: "downloading" }>; run: RunAction }) {
  const { t } = useTranslation("voice");
  return (
    <>
      <progress className={styles.progress} value={status.received} max={status.total} aria-label={t("melotts.download")} />
      <p className={controls.hint} role="status">
        {t("melotts.downloading", { received: toMb(status.received), total: toMb(status.total) })}
      </p>
      <div>
        <Button isSmall onClick={() => run(cancelMelottsDownload)}>
          {t("melotts.cancel")}
        </Button>
      </div>
    </>
  );
}

function InstalledVoice({ status, run }: { status: MelottsStatus; run: RunAction }) {
  const { t } = useTranslation("voice");
  return (
    <>
      <p className={status.state === "failed" ? styles.problem : styles.state} role="status">
        {t(`melotts.states.${status.state}`)}
      </p>
      <div className={styles.buttons}>
        {status.state === "failed" && (
          <Button isSmall onClick={() => run(() => setMelottsWanted(true))}>
            {t("melotts.restart")}
          </Button>
        )}
        <Button isSmall variant="danger" onClick={() => run(removeVoice)}>
          {t("melotts.remove")}
        </Button>
      </div>
    </>
  );
}

type RunAction = (action: () => Promise<void>) => void;

/** Installs the local voice and shows what it is doing. It runs while this is open, so it can be tried. */
export function MelottsPanel() {
  const { t } = useTranslation("voice");
  const status = useMelottsStore((state) => state.status);
  const [hasFailed, setHasFailed] = useState(false);

  useEffect(() => {
    useMelottsStore.setState({ isOpenOnPage: true });
    return () => useMelottsStore.setState({ isOpenOnPage: false });
  }, []);

  const run: RunAction = (action) => {
    setHasFailed(false);
    action().catch(() => setHasFailed(true));
  };

  return (
    <div className={controls.field}>
      {status.state === "unavailable" && <p className={styles.state}>{t("melotts.states.unavailable")}</p>}
      {status.state === "missing" && <GetVoice status={status} run={run} />}
      {status.state === "downloading" && <Downloading status={status} run={run} />}
      {status.state === "unpacking" && <p className={styles.state} role="status">{t("melotts.states.unpacking")}</p>}
      {["off", "starting", "running", "failed"].includes(status.state) && <InstalledVoice status={status} run={run} />}
      {hasFailed && (
        <p className={styles.problem} role="alert">
          {t("melotts.actionFailed")}
        </p>
      )}
    </div>
  );
}
