import { useEffect, useRef, useState, type CSSProperties } from "react";
import { appIcon, type AppEntry } from "../lib/ipc";
import styles from "./ResultRow.module.css";

interface Props {
  id: string;
  app: AppEntry;
  selected: boolean;
  /** Cmd+number shortcut to show, while Cmd is held. */
  hint: number | undefined;
  onOpen: () => void;
}

export function ResultRow({ id, app, selected, hint, onOpen }: Props) {
  const ref = useRef<HTMLLIElement>(null);
  const [icon, setIcon] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    appIcon(app.path)
      .then((url) => {
        if (!cancelled) setIcon(url);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [app.path]);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <li
      ref={ref}
      id={id}
      role="option"
      aria-selected={selected}
      className={selected ? `${styles.row} ${styles.selected}` : styles.row}
      // Keep focus in the search field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={onOpen}
    >
      {icon ? <img className={styles.icon} src={icon} alt="" /> : <span className={styles.icon} />}
      <span className={styles.name}>{app.name}</span>
      {hint !== undefined && (
        <kbd
          className={styles.hint}
          aria-label={`Command ${hint}`}
          // Stagger the pop-in from the top row down.
          style={{ "--hint-index": hint - 1 } as CSSProperties}
        >
          {hint}
        </kbd>
      )}
    </li>
  );
}
