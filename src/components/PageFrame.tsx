import type { ReactNode } from "react";
import styles from "./PageFrame.module.css";

interface PageFrameProps {
  title: string;
  hint?: string;
  /** Extra header content after the title, such as the live badge. */
  headerExtra?: ReactNode;
  status?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}

export function PageFrame({ title, hint, headerExtra, status, actions, children }: PageFrameProps) {
  return (
    <div className={styles.frame}>
      <header className={styles.header}>
        <h1 className={styles.title}>{title}</h1>
        {headerExtra}
        {hint && <span className={styles.hint}>{hint}</span>}
      </header>
      <main className={styles.body}>{children}</main>
      <footer className={styles.footer}>
        <div className={styles.status}>{status}</div>
        <div className={styles.actions}>{actions}</div>
      </footer>
    </div>
  );
}
