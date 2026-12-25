import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { useGoal } from "../../hooks/useGoal";
import { useItemName, useSceneEditor } from "../../hooks/useSceneEditor";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { useSceneStore } from "../../stores/sceneStore";
import type { SceneItem } from "../../utils/scenes";
import styles from "./SourceRow.module.css";

/** Why an item cannot be seen, if there is a reason. */
function SourceState({ item }: { item: SceneItem }) {
  const { t } = useTranslation("broadcast");
  const { target } = useGoal();
  const state = useBroadcastStore((store) => store.status?.parts.find((part) => part.id === item.id)?.state);
  if (item.isHidden) return <span className={styles.state}>{t("sources.state.hidden")}</span>;
  if (item.content.kind === "goal" && target === null) {
    return <span className={styles.state}>{t("widgets.goal.subNone")}</span>;
  }
  if (item.content.kind === "image" && (state === "gone" || state === "failed")) {
    return <span className={`${styles.state} ${styles.bad}`}>{t("sources.state.imageGone")}</span>;
  }
  if (state === "gone" || state === "failed" || state === "minimized") {
    return <span className={`${styles.state} ${styles.bad}`}>{t(`sources.state.${state}`)}</span>;
  }
  return null;
}

interface SourceRowProps {
  item: SceneItem;
  isFront: boolean;
  isBack: boolean;
}

/** One item of the scene, with its order, visibility, lock and removal. */
export function SourceRow({ item, isFront, isBack }: SourceRowProps) {
  const { t } = useTranslation("broadcast");
  const name = useItemName()(item);
  const isSelected = useSceneStore((state) => state.selectedId === item.id);
  const isAsked = useSceneStore((state) => state.askedId === item.id);
  const select = useSceneStore((state) => state.select);
  const askToRemove = useSceneStore((state) => state.askToRemove);
  const { change, shift, remove, confirmRemoval } = useSceneEditor();

  if (isAsked) {
    return (
      <li className={`${styles.row} ${styles.selected}`}>
        <span className={styles.question}>{t("sources.removeQuestion", { name })}</span>
        <Button isSmall autoFocus onClick={() => askToRemove(null)}>
          {t("sources.keep")}
        </Button>
        <Button isSmall variant="danger" onClick={() => confirmRemoval(item.id)}>
          {t("sources.removeConfirm")}
        </Button>
      </li>
    );
  }
  return (
    <li className={isSelected ? `${styles.row} ${styles.selected}` : styles.row}>
      <button type="button" className={styles.name} aria-pressed={isSelected} onClick={() => select(item.id)}>
        <Icon name={item.content.kind} size={17} />
        <span className={styles.text}>
          <span className={styles.label} title={name}>
            {name}
          </span>
          <SourceState item={item} />
        </span>
      </button>
      <IconButton
        icon="up"
        label={t("sources.forward", { name })}
        disabled={isFront}
        onClick={() => shift(item.id, 1)}
      />
      <IconButton
        icon="down"
        label={t("sources.backward", { name })}
        disabled={isBack}
        onClick={() => shift(item.id, -1)}
      />
      <IconButton
        icon={item.isHidden ? "eyeOff" : "eye"}
        label={t(item.isHidden ? "sources.show" : "sources.hide", { name })}
        aria-pressed={item.isHidden}
        onClick={() => change(item.id, { isHidden: !item.isHidden })}
      />
      <IconButton
        icon={item.isLocked ? "lock" : "unlock"}
        label={t(item.isLocked ? "sources.unlock" : "sources.lock", { name })}
        aria-pressed={item.isLocked}
        onClick={() => change(item.id, { isLocked: !item.isLocked })}
      />
      <IconButton icon="trash" label={t("sources.remove", { name })} onClick={() => remove(item.id)} />
    </li>
  );
}
