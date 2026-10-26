/** A visual row of a sectioned grid: the flat index of its first cell and its length. */
export interface Row {
  start: number;
  length: number;
}

/** The rows of sections with `sizes` cells each, `columns` wide (every section starts a row). */
export function gridRows(sizes: number[], columns: number): Row[] {
  const rows: Row[] = [];
  let start = 0;
  for (const size of sizes) {
    for (let offset = 0; offset < size; offset += columns) {
      rows.push({ start: start + offset, length: Math.min(columns, size - offset) });
    }
    start += size;
  }
  return rows;
}

/**
 * The cell in the same column of the row `delta` rows away (clamped to the grid); a shorter row
 * gives its last cell.
 */
export function moveVertically(index: number, delta: number, rows: Row[]): number {
  const current = rows.findIndex((r) => index < r.start + r.length);
  if (current === -1) return index;
  const target = rows[Math.min(Math.max(current + delta, 0), rows.length - 1)];
  if (!target) return index;
  const column = index - (rows[current]?.start ?? 0);
  return target.start + Math.min(column, target.length - 1);
}
