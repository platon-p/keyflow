import type { Ref } from "react";
import styles from "./SearchField.module.css";

interface Props {
  ref: Ref<HTMLInputElement>;
  value: string;
  activeId: string | undefined;
  onChange: (value: string) => void;
}

export function SearchField({ ref, value, activeId, onChange }: Props) {
  return (
    <input
      ref={ref}
      className={styles.input}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder="Search apps…"
      autoFocus
      spellCheck={false}
      autoComplete="off"
      autoCorrect="off"
      role="combobox"
      aria-expanded
      aria-controls="results"
      aria-activedescendant={activeId}
    />
  );
}
