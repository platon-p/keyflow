import type { AppEntry } from "../lib/ipc";
import { ResultRow } from "./ResultRow";
import styles from "./ResultList.module.css";

interface Props {
  results: AppEntry[];
  selected: number;
  showEmpty: boolean;
  onOpen: (index: number) => void;
}

export const rowId = (index: number) => `result-${index}`;

export function ResultList({ results, selected, showEmpty, onOpen }: Props) {
  if (results.length === 0) {
    return <div className={styles.empty}>{showEmpty ? "No results" : null}</div>;
  }
  return (
    <ul id="results" role="listbox" className={styles.list}>
      {results.map((app, i) => (
        <ResultRow
          key={app.path}
          id={rowId(i)}
          app={app}
          selected={i === selected}
          onOpen={() => onOpen(i)}
        />
      ))}
    </ul>
  );
}
