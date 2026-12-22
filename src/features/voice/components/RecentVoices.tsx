import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import { MAX_NOTE_LENGTH, type RecentVoice } from "../recentVoices";
import controls from "./controls.module.css";
import styles from "./RecentVoices.module.css";

interface RecentVoiceRowProps {
  voice: RecentVoice;
  isCurrent: boolean;
  onPick: () => void;
  onForget: () => void;
  onNote: (note: string) => void;
}

function RecentVoiceRow({ voice, isCurrent, onPick, onForget, onNote }: RecentVoiceRowProps) {
  const { t } = useTranslation("voice");
  const [draft, setDraft] = useState<string | null>(null);

  const saveNote = (event: FormEvent) => {
    event.preventDefault();
    if (draft !== null) onNote(draft);
    setDraft(null);
  };

  if (draft !== null) {
    return (
      <li className={styles.item}>
        <form className={styles.noteForm} onSubmit={saveNote}>
          <input
            className={`${controls.input} ${styles.noteInput}`}
            type="text"
            value={draft}
            maxLength={MAX_NOTE_LENGTH}
            placeholder={t("recentVoices.notePlaceholder")}
            aria-label={t("recentVoices.noteFor", { voice: voice.id })}
            autoComplete="off"
            spellCheck={false}
            autoFocus
            onChange={(event) => setDraft(event.target.value)}
          />
          <Button isSmall type="submit">
            {t("recentVoices.saveNote")}
          </Button>
          <Button isSmall onClick={() => setDraft(null)}>
            {t("recentVoices.cancelNote")}
          </Button>
        </form>
        <span className={styles.id}>{voice.id}</span>
      </li>
    );
  }

  return (
    <li className={isCurrent ? `${styles.item} ${styles.current}` : styles.item}>
      <button
        type="button"
        className={styles.pick}
        aria-pressed={isCurrent}
        title={t("recentVoices.use", { voice: voice.id })}
        onClick={onPick}
      >
        {voice.note !== "" && <span className={styles.note}>{voice.note}</span>}
        <span className={styles.id}>{voice.id}</span>
      </button>
      <Button isSmall onClick={() => setDraft(voice.note)}>
        {t(voice.note === "" ? "recentVoices.addNote" : "recentVoices.editNote")}
      </Button>
      <button
        type="button"
        className={styles.forget}
        aria-label={t("recentVoices.forget", { voice: voice.id })}
        onClick={onForget}
      >
        <span aria-hidden="true">×</span>
      </button>
    </li>
  );
}

interface RecentVoicesProps {
  voices: readonly RecentVoice[];
  /** The id in the voice field now; its entry is marked as the one in use. */
  current: string;
  onPick: (id: string) => void;
  onForget: (id: string) => void;
  onNote: (id: string, note: string) => void;
}

/** Voice ids that worked before, each with an optional note, to put back with one click. */
export function RecentVoices({ voices, current, onPick, onForget, onNote }: RecentVoicesProps) {
  const { t } = useTranslation("voice");
  if (voices.length === 0) return null;

  return (
    <div className={controls.field}>
      <span className={controls.label}>{t("recentVoices.title")}</span>
      <ul className={styles.list}>
        {voices.map((voice) => (
          <RecentVoiceRow
            key={voice.id}
            voice={voice}
            isCurrent={voice.id === current.trim()}
            onPick={() => onPick(voice.id)}
            onForget={() => onForget(voice.id)}
            onNote={(note) => onNote(voice.id, note)}
          />
        ))}
      </ul>
      <p className={controls.hint}>{t("recentVoices.hint")}</p>
    </div>
  );
}
