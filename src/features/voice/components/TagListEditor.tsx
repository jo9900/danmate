import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import controls from "./controls.module.css";
import styles from "./TagListEditor.module.css";

interface TagListEditorProps {
  title: string;
  hint: string;
  placeholder: string;
  values: readonly string[];
  onChange: (values: string[]) => void;
}

export function TagListEditor({ title, hint, placeholder, values, onChange }: TagListEditorProps) {
  const { t } = useTranslation("voice");
  const [input, setInput] = useState("");

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    const value = input.trim();
    setInput("");
    if (value === "" || values.includes(value)) return;
    onChange([...values, value]);
  };

  return (
    <form className={styles.editor} onSubmit={handleSubmit}>
      <label className={controls.field}>
        <span className={controls.toggleTitle}>{title}</span>
        <span className={controls.hint}>{hint}</span>
        <span className={styles.addRow}>
          <input
            className={controls.input}
            type="text"
            value={input}
            placeholder={placeholder}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => setInput(event.target.value)}
          />
          <Button type="submit" disabled={input.trim() === ""}>
            {t("rules.add")}
          </Button>
        </span>
      </label>
      {values.length === 0 && <p className={controls.hint}>{t("rules.empty")}</p>}
      {values.length > 0 && (
        <ul className={styles.tags}>
          {values.map((value) => (
            <li key={value} className={styles.tag}>
              <span className={styles.tagText}>{value}</span>
              <button
                type="button"
                className={styles.remove}
                aria-label={t("rules.remove", { value })}
                onClick={() => onChange(values.filter((current) => current !== value))}
              >
                <span aria-hidden="true">×</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </form>
  );
}
