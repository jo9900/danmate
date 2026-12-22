import type { InputHTMLAttributes } from "react";
import styles from "./Toggle.module.css";

interface ToggleProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "onChange" | "checked"> {
  isOn: boolean;
  onChange: (isOn: boolean) => void;
}

/** An on/off switch. Give it an `aria-label` unless it sits inside a `<label>`. */
export function Toggle({ isOn, onChange, ...rest }: ToggleProps) {
  return (
    <input
      type="checkbox"
      role="switch"
      className={styles.toggle}
      checked={isOn}
      onChange={(event) => onChange(event.target.checked)}
      {...rest}
    />
  );
}
