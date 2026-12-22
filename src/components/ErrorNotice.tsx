import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { CommandError } from "../services/commandError";
import { errorMessageKey } from "../utils/errorMessage";
import styles from "./ErrorNotice.module.css";

const KEY_SHOWING_DETAIL = "errors.unexpected";

interface ErrorNoticeProps {
  error: CommandError;
  /** Says what failed, before the explanation of the error itself. */
  context?: string;
  children?: ReactNode;
}

/** Explains a backend error in the user's language and says what to do next. */
export function ErrorNotice({ error, context, children }: ErrorNoticeProps) {
  const { t } = useTranslation();
  const messageKey = errorMessageKey(error.code);
  const showsDetail = error.detail && messageKey === KEY_SHOWING_DETAIL;
  return (
    <div className={styles.notice} role="alert">
      {context && <strong className={styles.context}>{context}</strong>}
      <span>{t(messageKey)}</span>
      {showsDetail && <span className={styles.detail}>{error.detail}</span>}
      {children}
    </div>
  );
}
