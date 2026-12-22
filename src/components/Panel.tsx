import type { ReactNode } from "react";
import styles from "./Panel.module.css";

interface PanelProps {
  title: string;
  children?: ReactNode;
  emptyText?: string;
  className?: string;
  /** Controls shown at the right end of the panel head. */
  actions?: ReactNode;
  /** Removes the body padding, for lists that run edge to edge. */
  isFlush?: boolean;
}

export function Panel({ title, children, emptyText, className, actions, isFlush = false }: PanelProps) {
  const classNames = className ? `${styles.panel} ${className}` : styles.panel;
  return (
    <section className={classNames}>
      <div className={styles.head}>
        <h2 className={styles.title}>{title}</h2>
        {actions}
      </div>
      <div className={isFlush ? `${styles.body} ${styles.flush}` : styles.body}>
        {children ?? <p className={styles.empty}>{emptyText}</p>}
      </div>
    </section>
  );
}
