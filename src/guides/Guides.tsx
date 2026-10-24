import { useEffect, useState } from "react";
import { onGuidesUpdate, type GuidesUpdate } from "../lib/ipc";
import styles from "./Guides.module.css";

/** The alignment guides drawn over the whole monitor while the panel is dragged. */
export function Guides() {
  const [guides, setGuides] = useState<GuidesUpdate | null>(null);

  useEffect(() => {
    const unlisten = onGuidesUpdate(setGuides);
    return () => {
      void unlisten.then((u) => u());
    };
  }, []);

  if (!guides) return null;
  const { left, right, top, snapX, snapY } = guides;
  const vertical = snapX ? `${styles.guide} ${styles.snapped}` : styles.guide;
  const horizontal = snapY ? `${styles.guide} ${styles.snapped}` : styles.guide;

  return (
    <svg className={styles.svg} aria-hidden>
      <line className={vertical} x1={left} x2={left} y1={0} y2="100%" />
      <line className={vertical} x1={right} x2={right} y1={0} y2="100%" />
      <line className={horizontal} x1={0} x2="100%" y1={top} y2={top} />
    </svg>
  );
}
