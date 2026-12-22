import styles from "./controls.module.css";

interface ToggleRowProps {
  title: string;
  hint?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export function ToggleRow({ title, hint, checked, onChange }: ToggleRowProps) {
  return (
    <label className={styles.toggleRow}>
      <span className={styles.toggleText}>
        <span className={styles.toggleTitle}>{title}</span>
        {hint && <span className={styles.hint}>{hint}</span>}
      </span>
      <input
        className={styles.switch}
        type="checkbox"
        role="switch"
        checked={checked}
        onChange={(event) => onChange(event.target.checked)}
      />
    </label>
  );
}
