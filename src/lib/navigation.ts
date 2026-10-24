/** Moves the selection by `delta`, clamped to the list (no wrap-around). */
export function moveSelection(index: number, delta: number, count: number): number {
  if (count === 0) return 0;
  return Math.min(Math.max(index + delta, 0), count - 1);
}
