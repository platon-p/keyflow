import type { Ref } from "react";
import styles from "./SearchField.module.css";

interface Props {
  ref: Ref<HTMLInputElement>;
  value: string;
  activeId: string | undefined;
  onChange: (value: string) => void;
  placeholder?: string;
  /** Id of the list the field controls. */
  controls?: string;
}

export function SearchField({
  ref,
  value,
  activeId,
  onChange,
  placeholder = "Search commands…",
  controls = "results",
}: Props) {
  return (
    <input
      ref={ref}
      className={styles.input}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder={placeholder}
      autoFocus
      spellCheck={false}
      autoComplete="off"
      autoCorrect="off"
      role="combobox"
      aria-expanded
      aria-controls={controls}
      aria-activedescendant={activeId}
    />
  );
}
