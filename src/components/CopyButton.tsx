import { useTranslation } from "react-i18next";
import { useTransientValue } from "../hooks/useTransientValue";
import { copyText } from "../services/clipboard";
import { Button } from "./Button";
import { Icon } from "./Icon";

const FEEDBACK_MS = 1600;

type CopyOutcome = "copied" | "copyFailed";

interface CopyButtonProps {
  /** Text to copy; the button is disabled while it is null. */
  text: string | null;
  label?: string;
  isSmall?: boolean;
}

export function CopyButton({ text, label, isSmall = false }: CopyButtonProps) {
  const { t } = useTranslation();
  const [outcome, showOutcome] = useTransientValue<CopyOutcome>(FEEDBACK_MS);

  const copy = () => {
    if (text === null) return;
    copyText(text)
      .then(() => showOutcome("copied"))
      .catch(() => showOutcome("copyFailed"));
  };

  return (
    <Button isSmall={isSmall} disabled={text === null} onClick={copy}>
      {!isSmall && <Icon name="copy" size={14} />}
      <span role="status">{outcome ? t(`action.${outcome}`) : (label ?? t("action.copy"))}</span>
    </Button>
  );
}
