import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import type { Pronunciation } from "../../../services/tts";
import { pronunciationProblem } from "../minimaxTuning";
import controls from "./controls.module.css";
import styles from "./PronunciationEditor.module.css";

interface PronunciationEditorProps {
  entries: readonly Pronunciation[];
  onChange: (entries: Pronunciation[]) => void;
}

/** Tells the voice how to say certain words: the word as written, and how it should sound. */
export function PronunciationEditor({ entries, onChange }: PronunciationEditorProps) {
  const { t } = useTranslation("voice");
  const [word, setWord] = useState("");
  const [reading, setReading] = useState("");
  const [problem, setProblem] = useState<string | null>(null);

  const add = (event: FormEvent) => {
    event.preventDefault();
    const entry = { word: word.trim(), reading: reading.trim() };
    const found = pronunciationProblem(entry, entries.length);
    setProblem(found);
    if (found) return;
    onChange([...entries.filter((known) => known.word !== entry.word), entry]);
    setWord("");
    setReading("");
  };

  return (
    <div className={controls.field}>
      <span className={controls.label}>{t("pronunciation.title")}</span>
      {entries.length > 0 && (
        <ul className={styles.list}>
          {entries.map((entry) => (
            <li key={entry.word} className={styles.item}>
              <span className={styles.word}>{entry.word}</span>
              <span className={styles.reading}>{entry.reading}</span>
              <button
                type="button"
                className={styles.remove}
                aria-label={t("pronunciation.remove", { word: entry.word })}
                onClick={() => onChange(entries.filter((known) => known.word !== entry.word))}
              >
                <span aria-hidden="true">×</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <form className={styles.form} onSubmit={add}>
        <input
          className={controls.input}
          type="text"
          value={word}
          placeholder={t("pronunciation.word")}
          aria-label={t("pronunciation.word")}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => setWord(event.target.value)}
        />
        <input
          className={controls.input}
          type="text"
          value={reading}
          placeholder={t("pronunciation.reading")}
          aria-label={t("pronunciation.reading")}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => setReading(event.target.value)}
        />
        <Button type="submit" disabled={word.trim() === "" || reading.trim() === ""}>
          {t("pronunciation.add")}
        </Button>
      </form>
      {problem && (
        <p className={styles.problem} role="alert">
          {t(`pronunciation.problems.${problem}`)}
        </p>
      )}
      <p className={controls.hint}>{t("pronunciation.hint")}</p>
    </div>
  );
}
