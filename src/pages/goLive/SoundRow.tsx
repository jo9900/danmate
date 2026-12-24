import { useTranslation } from "react-i18next";
import { openMicrophoneSettings } from "../../services/systemSettings";
import { Button } from "../../components/Button";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { meterLevel, type SavedSound } from "../../utils/broadcast";
import styles from "./SoundRow.module.css";

const PERCENT = 100;
const MAX_VOLUME_PERCENT = 200;

function SoundMeter({ id, isMuted }: Pick<SavedSound, "id" | "isMuted">) {
  const { t } = useTranslation("broadcast");
  const peak = useBroadcastStore((state) => state.status?.sounds.find((sound) => sound.id === id)?.peak ?? 0);
  return (
    <progress
      className={isMuted ? `${styles.meter} ${styles.dimmed}` : styles.meter}
      aria-label={t("sounds.level")}
      max={1}
      value={meterLevel(peak)}
    />
  );
}

function SoundStateText({ sound }: { sound: SavedSound }) {
  const { t } = useTranslation("broadcast");
  const state = useBroadcastStore((store) => store.status?.sounds.find(({ id }) => id === sound.id)?.state);
  const isQuiet = useBroadcastStore((store) => store.quietIds.includes(sound.id));

  if (sound.isMuted) return <span className={styles.state}>{t("sounds.state.muted")}</span>;
  if (state === undefined) return null;
  if (state === "waiting") {
    const key = sound.input.kind === "device" ? "sounds.state.unplugged" : "sounds.state.notRunning";
    return <span className={`${styles.state} ${styles.waiting}`}>{t(key)}</span>;
  }
  if (state !== "open") return <span className={`${styles.state} ${styles.bad}`}>{t(`sounds.state.${state}`)}</span>;
  return isQuiet ? (
    <span className={styles.state}>{t("sounds.state.quiet")}</span>
  ) : (
    <span className={`${styles.state} ${styles.good}`}>{t("sounds.state.heard")}</span>
  );
}

interface SoundRowProps {
  sound: SavedSound;
  onChange: (patch: Partial<Pick<SavedSound, "volume" | "isMuted">>) => void;
  onRemove: () => void;
}

/** One sound of the broadcast: whether it can be heard right now, its volume, mute and remove. */
export function SoundRow({ sound, onChange, onRemove }: SoundRowProps) {
  const { t } = useTranslation("broadcast");
  const isDenied = useBroadcastStore(
    (state) => state.status?.sounds.find(({ id }) => id === sound.id)?.state === "denied",
  );
  const percent = Math.round(sound.volume * PERCENT);
  return (
    <li className={styles.row}>
      <span className={styles.name}>
        <span className={styles.label} title={sound.label}>
          {sound.label}
        </span>
        <SoundStateText sound={sound} />
      </span>
      {isDenied ? (
        <Button isSmall onClick={() => void openMicrophoneSettings().catch(() => undefined)}>
          {t("sounds.openSettings")}
        </Button>
      ) : (
        <SoundMeter id={sound.id} isMuted={sound.isMuted} />
      )}
      <input
        type="range"
        className={styles.volume}
        aria-label={t("sounds.volume", { name: sound.label })}
        min={0}
        max={MAX_VOLUME_PERCENT}
        value={percent}
        onChange={(event) => onChange({ volume: Number(event.target.value) / PERCENT })}
      />
      <span className={styles.percent}>{t("sounds.percent", { value: percent })}</span>
      <Button
        isSmall
        aria-pressed={sound.isMuted}
        aria-label={t("sounds.muteLabel", { name: sound.label })}
        onClick={() => onChange({ isMuted: !sound.isMuted })}
      >
        {t("sounds.mute")}
      </Button>
      <Button isSmall aria-label={t("sounds.removeLabel", { name: sound.label })} onClick={onRemove}>
        {t("sounds.remove")}
      </Button>
    </li>
  );
}
