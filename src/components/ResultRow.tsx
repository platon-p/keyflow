import { useEffect, useRef, useState } from "react";
import { appIcon, type AppEntry } from "../lib/ipc";
import styles from "./ResultRow.module.css";

interface Props {
  id: string;
  app: AppEntry;
  selected: boolean;
  onOpen: () => void;
}

export function ResultRow({ id, app, selected, onOpen }: Props) {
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
    </li>
  );
}
