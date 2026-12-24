import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { useSceneStore } from "../../stores/sceneStore";
import styles from "./ScenesBar.module.css";

interface ScenesBarProps {
  onManage: () => void;
}

/** One click puts another scene on air. */
export function ScenesBar({ onManage }: ScenesBarProps) {
  const { t } = useTranslation("broadcast");
  const book = useSceneStore((state) => state.book);
  const switchTo = useSceneStore((state) => state.switchTo);
  return (
    <>
      <div className={styles.scenes} role="group" aria-label={t("scenes.title")}>
        {book?.scenes.map(({ id, name }) => (
          <button
            key={id}
            type="button"
            className={styles.scene}
            aria-pressed={id === book.currentId}
            title={name}
            onClick={() => switchTo(id)}
          >
            {name}
          </button>
        ))}
      </div>
      <Button isSmall onClick={onManage}>
        {t("scenes.manage")}
      </Button>
    </>
  );
}
