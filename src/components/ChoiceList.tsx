import styles from "./ChoiceList.module.css";

export interface ChoiceItem {
  key: string;
  title: string;
  sub?: string;
  /** Short note at the right end, such as "added". */
  tag?: string;
  isMarked?: boolean;
  isDisabled?: boolean;
  onChoose: () => void;
}

interface ChoiceListProps {
  heading: string;
  items: readonly ChoiceItem[];
  emptyText?: string;
}

/** A headed group of things to pick from. Hidden when it is empty and has nothing to say. */
export function ChoiceList({ heading, items, emptyText }: ChoiceListProps) {
  if (items.length === 0 && !emptyText) return null;
  return (
    <section>
      <h3 className={styles.heading}>{heading}</h3>
      {items.length === 0 && <p className={styles.empty}>{emptyText}</p>}
      <ul className={styles.list}>
        {items.map((item) => (
          <li key={item.key}>
            <button
              type="button"
              className={styles.item}
              aria-current={item.isMarked ? "true" : undefined}
              disabled={item.isDisabled}
              onClick={item.onChoose}
            >
              <span className={styles.text}>
                <span className={styles.title}>{item.title}</span>
                {item.sub && <span className={styles.sub}>{item.sub}</span>}
              </span>
              {item.tag && <span className={styles.tag}>{item.tag}</span>}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
