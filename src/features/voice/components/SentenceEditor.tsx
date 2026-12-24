import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import { PAUSE_SECONDS, SOUND_TAGS, pauseMarker, soundTag } from "../sentenceMarkup";
import { useVoiceStore } from "../store";
import { MAX_TEMPLATE_LENGTH, TEMPLATE_KINDS, type TemplateKind } from "../types";
import controls from "./controls.module.css";
import styles from "./SentenceEditor.module.css";

/** What each sentence can mention; the names match the placeholders `formatLine` fills. */
const PLACEHOLDERS: Record<TemplateKind, readonly string[]> = {
  gift: ["user", "giftName", "count"],
  guard: ["user", "levelName"],
  follow: ["user"],
};

interface SentenceRowProps {
  kind: TemplateKind;
}

function SentenceRow({ kind }: SentenceRowProps) {
  const { t } = useTranslation("voice");
  const saved = useVoiceStore((state) => state.settings.templates[kind] ?? "");
  const setTemplate = useVoiceStore((state) => state.setTemplate);
  const [draft, setDraft] = useState(saved);
  const inputRef = useRef<HTMLInputElement>(null);
  const builtIn = t(`templates.${kind}`, Object.fromEntries(PLACEHOLDERS[kind].map((name) => [name, `{${name}}`])));

  /** Puts `piece` where the cursor is, starting from the built-in sentence when the field is empty. */
  const insert = (piece: string) => {
    const base = draft === "" ? builtIn : draft;
    const input = inputRef.current;
    const at = draft === "" || !input ? base.length : (input.selectionStart ?? base.length);
    const next = `${base.slice(0, at)}${piece}${base.slice(at)}`.slice(0, MAX_TEMPLATE_LENGTH);
    setDraft(next);
    setTemplate(kind, next);
  };

  const reset = () => {
    setDraft("");
    setTemplate(kind, "");
  };

  return (
    <div className={controls.field}>
      <span className={controls.toggleTitle}>{t(`sentences.kinds.${kind}`)}</span>
      <input
        ref={inputRef}
        className={controls.input}
        type="text"
        value={draft}
        maxLength={MAX_TEMPLATE_LENGTH}
        placeholder={builtIn}
        aria-label={t(`sentences.kinds.${kind}`)}
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() => setTemplate(kind, draft)}
      />
      <div className={styles.buttons}>
        {PLACEHOLDERS[kind].map((name) => (
          <Button key={name} isSmall onClick={() => insert(`{${name}}`)}>
            {t(`sentences.placeholders.${name}`)}
          </Button>
        ))}
        {SOUND_TAGS.map((name) => (
          <Button key={name} isSmall onClick={() => insert(soundTag(name))}>
            {t(`sentences.sounds.${name}`)}
          </Button>
        ))}
        {PAUSE_SECONDS.map((seconds) => (
          <Button key={seconds} isSmall onClick={() => insert(pauseMarker(seconds))}>
            {t("sentences.pause", { seconds })}
          </Button>
        ))}
        <Button isSmall disabled={draft === ""} onClick={reset}>
          {t("sentences.reset")}
        </Button>
      </div>
    </div>
  );
}

/** Lets the streamer rewrite the thank-you sentences and drop sounds and short pauses into them. */
export function SentenceEditor() {
  const { t } = useTranslation("voice");
  const hasCustom = useVoiceStore((state) => Object.keys(state.settings.templates).length > 0);
  const [isOpen, setIsOpen] = useState(hasCustom);

  return (
    <div className={styles.editor}>
      <div>
        <Button isSmall aria-expanded={isOpen} onClick={() => setIsOpen((open) => !open)}>
          {t(isOpen ? "sentences.close" : "sentences.open")}
        </Button>
      </div>
      {isOpen && (
        <>
          <p className={controls.hint}>{t("sentences.hint")}</p>
          {TEMPLATE_KINDS.map((kind) => (
            <SentenceRow key={kind} kind={kind} />
          ))}
        </>
      )}
    </div>
  );
}
