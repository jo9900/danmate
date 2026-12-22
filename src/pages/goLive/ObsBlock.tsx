import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ErrorNotice } from "../../components/ErrorNotice";
import { ToggleRow } from "../../components/SettingRow";
import { TextField } from "../../components/TextField";
import { useObsConnection } from "../../hooks/useObsConnection";
import { useSetting } from "../../hooks/useSetting";
import { SETTING_KEYS } from "../../stores/settingKeys";
import styles from "./ObsBlock.module.css";

const MAX_PORT = 65535;

/** OBS connection: status, the connect form, and whether to push the stream settings automatically. */
export function ObsBlock() {
  const { t } = useTranslation("live");
  const obs = useObsConnection();
  const [autoPush, setAutoPush] = useSetting(SETTING_KEYS.obsAutoPush, true);
  const [isEditing, setIsEditing] = useState(false);
  // What is being typed in the port field; null while the field shows the saved port.
  const [portDraft, setPortDraft] = useState<string | null>(null);
  const { connected: isConnected, streaming: isStreaming } = obs.status;
  const showsForm = !isConnected || isEditing;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    void obs.connect().then((isDone) => {
      if (isDone) setIsEditing(false);
    });
  };

  const changePort = (text: string) => {
    setPortDraft(text);
    const port = Number(text);
    if (Number.isInteger(port) && port > 0 && port <= MAX_PORT) obs.setPort(port);
  };

  const statusSub = isConnected
    ? t(isStreaming ? "obs.connectedStreaming" : "obs.connectedSub", { host: obs.host, port: obs.port })
    : t("obs.disconnectedSub");

  return (
    <section className={styles.block} aria-label={t("obs.label")}>
      <div className={styles.status}>
        <span className={isConnected ? `${styles.dot} ${styles.dotOn}` : styles.dot} aria-hidden="true" />
        <span className={styles.statusText}>
          <strong>{t(isConnected ? "obs.connected" : "obs.disconnected")}</strong>
          <span className={styles.sub}>{statusSub}</span>
        </span>
        {isConnected && (
          <>
            <Button isSmall aria-pressed={isEditing} onClick={() => setIsEditing((editing) => !editing)}>
              {t("obs.edit")}
            </Button>
            <Button isSmall onClick={obs.disconnect}>
              {t("obs.disconnect")}
            </Button>
          </>
        )}
      </div>

      {showsForm && (
        <form className={styles.form} onSubmit={submit}>
          <TextField
            className={styles.host}
            label={t("obs.host")}
            isMono
            value={obs.host}
            onChange={(event) => obs.setHost(event.target.value)}
          />
          <TextField
            className={styles.port}
            label={t("obs.port")}
            isMono
            inputMode="numeric"
            value={portDraft ?? String(obs.port)}
            onChange={(event) => changePort(event.target.value)}
            onBlur={() => setPortDraft(null)}
          />
          <TextField
            className={styles.password}
            label={t("obs.password")}
            type="password"
            autoComplete="off"
            placeholder={t(obs.hasSavedPassword ? "obs.passwordSaved" : "obs.passwordOptional")}
            value={obs.password}
            onChange={(event) => obs.setPassword(event.target.value)}
          />
          <Button type="submit" disabled={obs.isConnecting || obs.host.trim().length === 0}>
            {t(obs.isConnecting ? "obs.connecting" : isConnected ? "obs.reconnect" : "obs.connect")}
          </Button>
        </form>
      )}
      {obs.error && <ErrorNotice error={obs.error} />}

      <ToggleRow title={t("obs.autoPush")} sub={t("obs.autoPushSub")} isOn={autoPush} onToggle={setAutoPush} />
      <p className={styles.sub}>{t(isConnected ? "obs.manualHint" : "obs.manualHintDisconnected")}</p>
    </section>
  );
}
