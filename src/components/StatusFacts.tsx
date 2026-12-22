import styles from "./StatusFacts.module.css";

export interface StatusFact {
  label: string;
  value: string;
}

interface StatusFactsProps {
  facts: readonly StatusFact[];
}

/** The footer's left side: short label and value pairs. */
export function StatusFacts({ facts }: StatusFactsProps) {
  return (
    <dl className={styles.facts}>
      {facts.map((fact) => (
        <div key={fact.label} className={styles.fact}>
          <dt>{fact.label}</dt>
          <dd className={styles.value}>{fact.value}</dd>
        </div>
      ))}
    </dl>
  );
}
