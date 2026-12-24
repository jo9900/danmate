import { useEffect, useRef, type MouseEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "./Button";
import styles from "./Dialog.module.css";

interface DialogProps {
  title: string;
  hint?: string;
  children: ReactNode;
  onClose: () => void;
}

/** A modal panel in the middle of the window. Escape and a click beside it close it. */
export function Dialog({ title, hint, children, onClose }: DialogProps) {
  const { t } = useTranslation();
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);

  const closeFromBackdrop = (event: MouseEvent) => {
    if (event.target === ref.current) onClose();
  };

  return (
    <dialog ref={ref} className={styles.dialog} aria-label={title} onCancel={onClose} onClick={closeFromBackdrop}>
      <div className={styles.content}>
        <header className={styles.head}>
          <h2 className={styles.title}>{title}</h2>
          <Button isSmall onClick={onClose}>
            {t("action.close")}
          </Button>
        </header>
        {hint && <p className={styles.hint}>{hint}</p>}
        <div className={styles.body}>{children}</div>
      </div>
    </dialog>
  );
}
