import { useState } from "react";
import styles from "./controls.module.css";

interface NumberRowProps {
  title: string;
  hint?: string;
  unit: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
}

export function NumberRow({ title, hint, unit, value, min, max, step = 1, onChange }: NumberRowProps) {
  // The typed text is kept separately so a half-typed number is not corrected mid-keystroke.
  const [text, setText] = useState(String(value));

  const handleChange = (raw: string) => {
    setText(raw);
    const parsed = Number.parseInt(raw, 10);
    if (Number.isNaN(parsed) || parsed < min || parsed > max) return;
    onChange(parsed);
  };

  const handleBlur = () => {
    const parsed = Number.parseInt(text, 10);
    const settled = Number.isNaN(parsed) ? value : Math.min(max, Math.max(min, parsed));
    setText(String(settled));
    if (settled !== value) onChange(settled);
  };

  return (
    <label className={styles.numberRow}>
      <span className={styles.toggleText}>
        <span className={styles.toggleTitle}>{title}</span>
        {hint && <span className={styles.hint}>{hint}</span>}
      </span>
      <input
        className={`${styles.input} ${styles.numberInput}`}
        type="number"
        inputMode="numeric"
        min={min}
        max={max}
        step={step}
        value={text}
        onChange={(event) => handleChange(event.target.value)}
        onBlur={handleBlur}
      />
      <span className={styles.unit}>{unit}</span>
    </label>
  );
}
