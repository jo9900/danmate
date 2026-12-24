import { useTranslation } from "react-i18next";
import { Panel } from "../../../components/Panel";
import type { LiveEventKind } from "../../../types/liveEvent";
import { useVoiceStore } from "../store";
import type { ReadRules } from "../types";
import { NumberRow } from "./NumberRow";
import { SentenceEditor } from "./SentenceEditor";
import { TagListEditor } from "./TagListEditor";
import { ToggleRow } from "./ToggleRow";
import styles from "./RulesPanel.module.css";

const KIND_ORDER: readonly LiveEventKind[] = ["chat", "gift", "superChat", "guard", "follow", "enter"];
const MAX_QUEUE_LIMIT = 30;
const MAX_CHAT_LENGTH = 200;
const MAX_CHAR_CAP = 1_000_000;
const CHAR_CAP_STEP = 1000;

export function RulesPanel() {
  const { t } = useTranslation("voice");
  const rules = useVoiceStore((state) => state.settings.rules);
  const setRules = useVoiceStore((state) => state.setRules);
  const update = (patch: Partial<ReadRules>) => setRules({ ...rules, ...patch });

  return (
    <Panel title={t("rules.title")}>
      {KIND_ORDER.map((kind) => (
        <ToggleRow
          key={kind}
          title={t(`rules.kinds.${kind}.title`)}
          hint={t(`rules.kinds.${kind}.example`)}
          checked={rules.kinds[kind]}
          onChange={(checked) => update({ kinds: { ...rules.kinds, [kind]: checked } })}
        />
      ))}
      <SentenceEditor />
      <hr className={styles.divider} />
      <ToggleRow
        title={t("rules.readChatNames")}
        hint={t("rules.readChatNamesHint")}
        checked={rules.readChatNames}
        onChange={(readChatNames) => update({ readChatNames })}
      />
      <ToggleRow
        title={t("rules.limitQueue")}
        hint={t("rules.limitQueueHint", { count: rules.queueLimit })}
        checked={rules.limitQueue}
        onChange={(limitQueue) => update({ limitQueue })}
      />
      {rules.limitQueue && (
        <NumberRow
          title={t("rules.queueLimit")}
          unit={t("rules.linesUnit")}
          value={rules.queueLimit}
          min={1}
          max={MAX_QUEUE_LIMIT}
          onChange={(queueLimit) => update({ queueLimit })}
        />
      )}
      <ToggleRow
        title={t("rules.skipNoise")}
        hint={t("rules.skipNoiseHint")}
        checked={rules.skipNoise}
        onChange={(skipNoise) => update({ skipNoise })}
      />
      <NumberRow
        title={t("rules.maxLength")}
        hint={t("rules.maxLengthHint")}
        unit={t("rules.charsUnit")}
        value={rules.maxLength}
        min={1}
        max={MAX_CHAT_LENGTH}
        onChange={(maxLength) => update({ maxLength })}
      />
      <ToggleRow
        title={t("rules.capChars")}
        hint={t("rules.capCharsHint")}
        checked={rules.capChars}
        onChange={(capChars) => update({ capChars })}
      />
      {rules.capChars && (
        <NumberRow
          title={t("rules.charCap")}
          unit={t("rules.charsUnit")}
          value={rules.charCap}
          min={CHAR_CAP_STEP}
          max={MAX_CHAR_CAP}
          step={CHAR_CAP_STEP}
          onChange={(charCap) => update({ charCap })}
        />
      )}
      <hr className={styles.divider} />
      <TagListEditor
        title={t("rules.blockedWords")}
        hint={t("rules.blockedWordsHint")}
        placeholder={t("rules.blockedWordsPlaceholder")}
        values={rules.blockedWords}
        onChange={(blockedWords) => update({ blockedWords })}
      />
      <TagListEditor
        title={t("rules.mutedUsers")}
        hint={t("rules.mutedUsersHint")}
        placeholder={t("rules.mutedUsersPlaceholder")}
        values={rules.mutedUsers}
        onChange={(mutedUsers) => update({ mutedUsers })}
      />
    </Panel>
  );
}
