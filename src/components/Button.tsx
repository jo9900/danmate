import type { ButtonHTMLAttributes } from "react";
import styles from "./Button.module.css";

type ButtonVariant = "primary" | "ghost" | "danger";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  isSmall?: boolean;
}

export function Button({ variant = "ghost", isSmall = false, className, type = "button", ...rest }: ButtonProps) {
  const classNames = [styles.button, styles[variant], isSmall && styles.small, className].filter(Boolean).join(" ");
  return <button type={type} className={classNames} {...rest} />;
}
