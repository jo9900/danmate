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

  // The owner decides whether Escape closes: left to the browser, the panel would vanish while
  // still in use. Listens on the document because a button that gets disabled drops the focus.
  useEffect(() => {
    const closeFromEscape = (event: KeyboardEvent) => {
      // While Chinese is being typed, Escape belongs to the input method.
      if (event.key !== "Escape" || event.isComposing) return;
      event.preventDefault();
      onClose();
    };
    document.addEventListener("keydown", closeFromEscape);
    return () => document.removeEventListener("keydown", closeFromEscape);
  }, [onClose]);

  const closeFromBackdrop = (event: MouseEvent) => {
    if (event.target === ref.current) onClose();
  };

  return (
    <dialog ref={ref} className={styles.dialog} aria-label={title} onClick={closeFromBackdrop}>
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
