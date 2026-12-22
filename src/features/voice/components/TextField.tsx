import type { InputHTMLAttributes } from "react";
import styles from "./controls.module.css";

interface TextFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "onChange" | "value" | "className"> {
  label: string;
  value: string;
  onChange: (value: string) => void;
  className?: string;
}

export function TextField({ label, value, onChange, className, type = "text", ...rest }: TextFieldProps) {
  const classNames = className ? `${styles.field} ${className}` : styles.field;
  return (
    <label className={classNames}>
      <span className={styles.label}>{label}</span>
      <input
        className={styles.input}
        type={type}
        value={value}
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => onChange(event.target.value)}
        {...rest}
      />
    </label>
  );
}
