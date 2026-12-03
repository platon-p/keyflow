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

/** Time elapsed since the rate update, in a single unit. */
export function rateAge(seconds: number, now: number): string {
  const age = Math.max(0, Math.floor(now - seconds));
  if (age < 60) return `${age}s ago`;
  if (age < 3600) return `${Math.floor(age / 60)}m ago`;
  if (age < 86400) return `${Math.floor(age / 3600)}h ago`;
  return `${Math.floor(age / 86400)}d ago`;
}

/** An English display name for a calculator unit or ISO currency code. */
export function unitName(unit: string): string {
  const names: Record<string, string> = {
    m: "meters",
    meter: "meters",
    meters: "meters",
    metre: "meters",
    metres: "meters",
    ft: "foot",
    foot: "foot",
    feet: "foot",
    km: "kilometers",
    kilometer: "kilometers",
    kilometers: "kilometers",
    kilometre: "kilometers",
    kilometres: "kilometers",
    mi: "miles",
    mile: "miles",
    miles: "miles",
    s: "seconds",
    sec: "seconds",
    second: "seconds",
    seconds: "seconds",
    min: "minutes",
    minute: "minutes",
    minutes: "minutes",
    h: "hours",
    hr: "hours",
    hour: "hours",
    hours: "hours",
  };
  if (names[unit]) return names[unit];
  const intlUnits: Record<string, string> = {
    cm: "centimeter",
    mm: "millimeter",
    in: "inch",
    yd: "yard",
    kg: "kilogram",
    g: "gram",
    lb: "pound",
    oz: "ounce",
    L: "liter",
    l: "liter",
    ml: "milliliter",
    "°C": "celsius",
    "°F": "fahrenheit",
    B: "byte",
  };
  if (intlUnits[unit]) {
    try {
      return (
        new Intl.NumberFormat("en", { style: "unit", unit: intlUnits[unit], unitDisplay: "long" })
          .formatToParts(2)
          .find((part) => part.type === "unit")?.value ?? unit
      );
    } catch {
      return unit;
    }
  }
  if (/^[A-Z]{3}$/.test(unit)) {
    try {
      return (
        new Intl.NumberFormat("en", { style: "currency", currency: unit, currencyDisplay: "name" })
          .formatToParts(2)
          .find((part) => part.type === "currency")?.value ?? unit
      );
    } catch {
      return unit;
    }
  }
  return unit;
}

/** "512 B", "14 KB", "3.2 MB". */
export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
