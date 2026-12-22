import type { InputHTMLAttributes, ReactNode } from "react";
import styles from "./TextField.module.css";

interface TextFieldProps extends InputHTMLAttributes<HTMLInputElement> {
  label: string;
  /** Buttons shown on the same line, after the input. */
  trailing?: ReactNode;
  isMono?: boolean;
}

export function TextField({ label, trailing, isMono = false, className, type = "text", ...rest }: TextFieldProps) {
  const fieldClassName = className ? `${styles.field} ${className}` : styles.field;
  return (
    <div className={fieldClassName}>
      <label className={styles.label}>
        <span className={styles.labelText}>{label}</span>
        <input type={type} className={isMono ? `${styles.input} ${styles.mono}` : styles.input} {...rest} />
      </label>
      {trailing}
    </div>
  );
}
