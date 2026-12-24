import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { IconButton } from "../../components/IconButton";
import { SegmentedControl } from "../../components/SegmentedControl";
import { SettingRow } from "../../components/SettingRow";
import { useFade } from "../../hooks/useBroadcastChoices";
import { useSceneStore } from "../../stores/sceneStore";
import { useSessionStore } from "../../stores/sessionStore";
import {
  addScene,
  copyScene,
  createScene,
  findFreeName,
  insertAfter,
  removeScene,
  renameScene,
  shiftScene,
  type Scene,
} from "../../utils/scenes";
import styles from "./ScenesDialog.module.css";

const LONGEST_NAME = 20;

interface SceneRowProps {
  scene: Scene;
  isFirst: boolean;
  isLast: boolean;
}

function SceneRow({ scene, isFirst, isLast }: SceneRowProps) {
  const { t } = useTranslation("broadcast");
  const edit = useSceneStore((state) => state.edit);
  const setHandle = useSceneStore((state) => state.setHandle);
  const isOn = useSceneStore((state) => state.book?.currentId === scene.id);
  const isLive = useSessionStore((state) => state.isLive);
  const [isAsking, setIsAsking] = useState(false);
  const [name, setName] = useState(scene.name);

  const saveName = () => {
    const next = name.trim();
    if (next && next !== scene.name) edit((book) => renameScene(book, scene.id, next));
    setName(next || scene.name);
  };
  const copy = () => {
    const { handles } = useSceneStore.getState();
    const { scene: copied, origins } = copyScene(scene, t("scenes.copyName", { name: scene.name }));
    for (const [id, origin] of origins) if (origin in handles) setHandle(id, handles[origin]);
    edit((book) => insertAfter(book, scene.id, copied));
  };

  if (isAsking) {
    return (
      <li className={styles.row}>
        <span className={styles.question}>{t("scenes.removeQuestion", { name: scene.name })}</span>
        <Button isSmall autoFocus onClick={() => setIsAsking(false)}>
          {t("sources.keep")}
        </Button>
        <Button isSmall variant="danger" onClick={() => edit((book) => removeScene(book, scene.id))}>
          {t("sources.removeConfirm")}
        </Button>
      </li>
    );
  }
  return (
    <li className={styles.row}>
      <input
        type="text"
        className={styles.name}
        aria-label={t("scenes.name")}
        maxLength={LONGEST_NAME}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={saveName}
        onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
      />
      {isOn && <span className={styles.tag}>{t(isLive ? "scenes.onAir" : "scenes.current")}</span>}
      <IconButton
        icon="up"
        label={t("scenes.earlier", { name: scene.name })}
        disabled={isFirst}
        onClick={() => edit((book) => shiftScene(book, scene.id, -1))}
      />
      <IconButton
        icon="down"
        label={t("scenes.later", { name: scene.name })}
        disabled={isLast}
        onClick={() => edit((book) => shiftScene(book, scene.id, 1))}
      />
      <IconButton icon="copy" label={t("scenes.copy", { name: scene.name })} onClick={copy} />
      <IconButton
        icon="trash"
        label={t(isOn && isLive ? "scenes.removeOnAir" : "scenes.remove", { name: scene.name })}
        disabled={(isFirst && isLast) || (isOn && isLive)}
        onClick={() => setIsAsking(true)}
      />
    </li>
  );
}

interface ScenesDialogProps {
  onClose: () => void;
}

/** Creates, names, copies, orders and deletes scenes, and sets how one changes into the next. */
export function ScenesDialog({ onClose }: ScenesDialogProps) {
  const { t } = useTranslation("broadcast");
  const book = useSceneStore((state) => state.book);
  const edit = useSceneStore((state) => state.edit);
  const [hasFade, setHasFade] = useFade();
  if (!book) return null;

  const create = () =>
    edit((before) => addScene(before, createScene(findFreeName(before, (number) => t("scenes.numbered", { number })))));
  const last = book.scenes.length - 1;
  return (
    <Dialog title={t("scenes.manage")} hint={t("scenes.hint")} onClose={onClose}>
      <ul className={styles.list}>
        {book.scenes.map((scene, index) => (
          <SceneRow key={scene.id} scene={scene} isFirst={index === 0} isLast={index === last} />
        ))}
      </ul>
      <Button onClick={create}>{t("scenes.create")}</Button>
      <SettingRow title={t("scenes.change")} sub={t("scenes.changeSub")}>
        <SegmentedControl
          label={t("scenes.change")}
          options={[
            { value: "fade", label: t("scenes.fade") },
            { value: "cut", label: t("scenes.cut") },
          ]}
          value={hasFade ? "fade" : "cut"}
          onChange={(value) => setHasFade(value === "fade")}
        />
      </SettingRow>
    </Dialog>
  );
}
