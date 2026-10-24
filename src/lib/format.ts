// Small display formatters.

/** "now", "5m", "3h", "2d", or a date for older times. `seconds` is Unix time. */
export function relativeTime(seconds: number, now = Date.now() / 1000): string {
  const age = Math.max(0, now - seconds);
  if (age < 60) return "now";
  if (age < 3600) return `${Math.floor(age / 60)}m`;
  if (age < 86400) return `${Math.floor(age / 3600)}h`;
  if (age < 7 * 86400) return `${Math.floor(age / 86400)}d`;
  return new Date(seconds * 1000).toLocaleDateString();
}

/** Full local date and time. */
export function dateTime(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString();
}

/** "512 B", "14 KB", "3.2 MB". */
export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
