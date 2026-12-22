import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import { TextField } from "./TextField";
import controls from "./controls.module.css";
import styles from "./ApiKeyField.module.css";

interface ApiKeyFieldProps {
  isSaved: boolean;
  value: string;
  onChange: (value: string) => void;
  onRemove: () => void;
}

/** A saved key is never shown again: it can only be replaced or removed. */
export function ApiKeyField({ isSaved, value, onChange, onRemove }: ApiKeyFieldProps) {
  const { t } = useTranslation("voice");
  const [isReplacing, setIsReplacing] = useState(false);

  const stopReplacing = () => {
    setIsReplacing(false);
    onChange("");
  };

  if (!isSaved || isReplacing) {
    return (
      <div className={styles.row}>
        <TextField
          className={styles.grow}
          label={t("form.apiKey")}
          type="password"
          value={value}
          placeholder={t("form.apiKeyPlaceholder")}
          onChange={onChange}
        />
        {isSaved && <Button onClick={stopReplacing}>{t("form.cancelReplace")}</Button>}
      </div>
    );
  }

  return (
    <div className={controls.field}>
      <span className={controls.label}>{t("form.apiKey")}</span>
      <div className={styles.row}>
        <span className={`${controls.input} ${styles.saved}`}>{t("form.apiKeySaved")}</span>
        <Button onClick={() => setIsReplacing(true)}>{t("form.replaceKey")}</Button>
        <Button variant="danger" onClick={onRemove}>
          {t("form.removeKey")}
        </Button>
      </div>
    </div>
  );
}
