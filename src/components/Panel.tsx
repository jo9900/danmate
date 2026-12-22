import type { ReactNode } from "react";
import styles from "./Panel.module.css";

interface PanelProps {
  title: string;
  children?: ReactNode;
  emptyText?: string;
  className?: string;
}

export function Panel({ title, children, emptyText, className }: PanelProps) {
  const classNames = className ? `${styles.panel} ${className}` : styles.panel;
  return (
    <section className={classNames}>
      <h2 className={styles.head}>{title}</h2>
      <div className={styles.body}>
        {children ?? <p className={styles.empty}>{emptyText}</p>}
      </div>
    </section>
  );
}
