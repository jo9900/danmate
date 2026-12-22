import type { ReactNode } from "react";
import { Toggle } from "./Toggle";
import styles from "./SettingRow.module.css";

interface RowTextProps {
  title: string;
  sub?: string;
}

function RowText({ title, sub }: RowTextProps) {
  return (
    <span className={styles.text}>
      <span className={styles.title}>{title}</span>
      {sub && <span className={styles.sub}>{sub}</span>}
    </span>
  );
}

interface SettingRowProps extends RowTextProps {
  children: ReactNode;
}

/** A labelled row with its controls at the right end. */
export function SettingRow({ title, sub, children }: SettingRowProps) {
  return (
    <div className={styles.row}>
      <RowText title={title} sub={sub} />
      {children}
    </div>
  );
}

interface ToggleRowProps extends RowTextProps {
  isOn: boolean;
  onToggle: (isOn: boolean) => void;
  disabled?: boolean;
}

/** A row that is one big label for its switch. */
export function ToggleRow({ title, sub, isOn, onToggle, disabled }: ToggleRowProps) {
  return (
    <label className={styles.row}>
      <RowText title={title} sub={sub} />
      <Toggle isOn={isOn} onChange={onToggle} disabled={disabled} />
    </label>
  );
}
