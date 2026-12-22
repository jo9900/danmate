import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { TextField } from "../../components/TextField";
import { useGoal } from "../../hooks/useGoal";
import { formatCount } from "../../utils/format";
import { goalProgress, parseGoalTarget } from "../../utils/goal";
import styles from "./GoalPanel.module.css";

interface GoalEditorProps {
  initialTarget: number | null;
  onSave: (target: number | null) => void;
  onCancel: () => void;
}

function GoalEditor({ initialTarget, onSave, onCancel }: GoalEditorProps) {
  const { t } = useTranslation("room");
  const [draft, setDraft] = useState(initialTarget === null ? "" : String(initialTarget));
  const parsedTarget = parseGoalTarget(draft);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (parsedTarget !== null) onSave(parsedTarget);
  };

  return (
    <form className={styles.editor} onSubmit={submit}>
      <TextField
        label={t("goal.targetLabel")}
        inputMode="numeric"
        autoFocus
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
      />
      <div className={styles.buttons}>
        <Button isSmall type="submit" disabled={parsedTarget === null}>
          {t("goal.save")}
        </Button>
        <Button isSmall onClick={onCancel}>
          {t("goal.cancel")}
        </Button>
        {initialTarget !== null && (
          <Button isSmall variant="danger" onClick={() => onSave(null)}>
            {t("goal.remove")}
          </Button>
        )}
      </div>
    </form>
  );
}

/** Follower goal: progress towards a target the streamer sets. */
export function GoalPanel() {
  const { t } = useTranslation("room");
  const { target, current, newFollows, setTarget } = useGoal();
  const [isEditing, setIsEditing] = useState(false);

  const save = (next: number | null) => {
    setTarget(next);
    setIsEditing(false);
  };

  if (isEditing) {
    return (
      <Panel title={t("goal.title")}>
        <GoalEditor initialTarget={target} onSave={save} onCancel={() => setIsEditing(false)} />
      </Panel>
    );
  }

  if (target === null) {
    return (
      <Panel title={t("goal.title")}>
        <div className={styles.none}>
          <span>{t("goal.empty")}</span>
          <Button isSmall onClick={() => setIsEditing(true)}>
            {t("goal.set")}
          </Button>
        </div>
      </Panel>
    );
  }

  const progress = goalProgress(current, target);
  const editButton = (
    <Button isSmall onClick={() => setIsEditing(true)}>
      {t("goal.edit")}
    </Button>
  );

  return (
    <Panel title={t("goal.title")} actions={editButton}>
      <div className={styles.numbers}>
        <strong className={styles.current}>{formatCount(current)}</strong>
        <span className={styles.target}>{t("goal.ofTarget", { target: formatCount(target) })}</span>
      </div>
      <progress value={progress.ratio} max={1} aria-label={t("goal.widgetLabel")} />
      <span className={styles.note}>
        {progress.isReached
          ? t("goal.reached", { follows: newFollows })
          : t("goal.remaining", { follows: newFollows, remaining: formatCount(progress.remaining) })}
      </span>
    </Panel>
  );
}
