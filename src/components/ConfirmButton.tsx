import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "./Button";
import styles from "./ConfirmButton.module.css";

interface ConfirmButtonProps {
  label: string;
  /** Asked after the first click, next to the confirm and cancel buttons. */
  question: string;
  confirmLabel: string;
  onConfirm: () => void;
  disabled?: boolean;
  isSmall?: boolean;
}

/** A destructive action that needs a second click to go through. */
export function ConfirmButton({ label, question, confirmLabel, onConfirm, disabled, isSmall }: ConfirmButtonProps) {
  const { t } = useTranslation();
  const [isAsking, setIsAsking] = useState(false);

  if (!isAsking) {
    return (
      <Button variant="danger" isSmall={isSmall} disabled={disabled} onClick={() => setIsAsking(true)}>
        {label}
      </Button>
    );
  }

  const confirm = () => {
    setIsAsking(false);
    onConfirm();
  };

  return (
    <span className={styles.confirm} role="group" aria-label={question}>
      <span className={styles.question}>{question}</span>
      <Button isSmall={isSmall} autoFocus onClick={() => setIsAsking(false)}>
        {t("action.cancel")}
      </Button>
      <Button variant="danger" isSmall={isSmall} disabled={disabled} onClick={confirm}>
        {confirmLabel}
      </Button>
    </span>
  );
}
