import type { UIEvent } from "react";
import type { Command } from "../lib/ipc";
import { ResultRow } from "./ResultRow";
import styles from "./ResultList.module.css";

/** Rows that get a Cmd+number shortcut, counted from the topmost visible one. */
export const NUMBERED_ROWS = 9;

interface Props {
  results: Command[];
  selected: number;
  firstVisible: number;
  showHints: boolean;
  showEmpty: boolean;
  /** Shown instead of rows when `showEmpty` (default "No results"). */
  emptyText?: string;
  onFirstVisibleChange: (index: number) => void;
  onOpen: (index: number) => void;
}

export const rowId = (index: number) => `result-${index}`;

export function ResultList({
  results,
  selected,
  firstVisible,
  showHints,
  showEmpty,
  emptyText = "No results",
  onFirstVisibleChange,
  onOpen,
}: Props) {
  if (results.length === 0) {
    return <div className={styles.empty}>{showEmpty ? emptyText : null}</div>;
  }

  // A row counts as visible once at least half of it is in view.
  function onScroll(e: UIEvent<HTMLUListElement>) {
    const list = e.currentTarget;
    const rows = Array.from(list.children) as HTMLElement[];
    const first = rows.findIndex((row) => row.offsetTop + row.offsetHeight / 2 >= list.scrollTop);
    onFirstVisibleChange(Math.max(first, 0));
  }

  return (
    <ul id="results" role="listbox" className={styles.list} onScroll={onScroll}>
      {results.map((command, i) => {
        const number = i - firstVisible + 1;
        return (
          <ResultRow
            key={command.id}
            id={rowId(i)}
            command={command}
            selected={i === selected}
            hint={showHints && number >= 1 && number <= NUMBERED_ROWS ? number : undefined}
            onOpen={() => onOpen(i)}
          />
        );
      })}
    </ul>
  );
}
