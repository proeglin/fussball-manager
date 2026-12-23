const nfMio = new Intl.NumberFormat("de-DE", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});
const nfInt = new Intl.NumberFormat("de-DE", {
  maximumFractionDigits: 0,
});

export const eur = (v: number) => {
  const abs = Math.abs(v);
  const sign = v < 0 ? "−" : "";
  return abs >= 1e6
    ? `${sign}${nfMio.format(abs / 1e6)} Mio. €`
    : `${sign}${nfInt.format(Math.round(abs / 1e3))} Tsd. €`;
};

export const eurSigned = (v: number) => {
  if (v === 0) return "±0,0 Mio. €";
  const abs = Math.abs(v);
  const sign = v > 0 ? "+" : "−";
  return abs >= 1e6
    ? `${sign}${nfMio.format(abs / 1e6)} Mio. €`
    : `${sign}${nfInt.format(Math.round(abs / 1e3))} Tsd. €`;
};

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

/**
 * Formatiert jedes Datum (ISO `YYYY-MM-DD`, ISO-Timestamp, `DD.MM.YYYY` oder `Date`)
 * einheitlich als `DD-MM-YYYY` (z. B. `14-08-2026`).
 */
export function formatDateDMY(value?: string | Date | null): string {
  if (value === null || value === undefined || value === "") return "";
  if (value instanceof Date) {
    if (Number.isNaN(value.getTime())) return "";
    return `${pad2(value.getDate())}-${pad2(value.getMonth() + 1)}-${value.getFullYear()}`;
  }
  const trimmed = value.trim();
  if (!trimmed) return "";

  // Reines ISO-Datum YYYY-MM-DD ohne Timezone-Shift direkt umstellen
  const isoDateOnly = /^(\d{4})-(\d{2})-(\d{2})$/.exec(trimmed);
  if (isoDateOnly) {
    return `${isoDateOnly[3]}-${isoDateOnly[2]}-${isoDateOnly[1]}`;
  }

  // Deutsches Punktformat DD.MM.YYYY -> DD-MM-YYYY
  const dotDate = /^(\d{2})\.(\d{2})\.(\d{4})$/.exec(trimmed);
  if (dotDate) {
    return `${dotDate[1]}-${dotDate[2]}-${dotDate[3]}`;
  }

  // Bereits im Zielformat DD-MM-YYYY
  if (/^\d{2}-\d{2}-\d{4}$/.test(trimmed)) {
    return trimmed;
  }

  // ISO-Timestamp oder allgemeines Datum
  const parsed = new Date(trimmed);
  if (!Number.isNaN(parsed.getTime())) {
    return `${pad2(parsed.getDate())}-${pad2(parsed.getMonth() + 1)}-${parsed.getFullYear()}`;
  }

  // Fallback auf führendes YYYY-MM-DD-Präfix
  const isoPrefix = /^(\d{4})-(\d{2})-(\d{2})/.exec(trimmed);
  if (isoPrefix) {
    return `${isoPrefix[3]}-${isoPrefix[2]}-${isoPrefix[1]}`;
  }

  return trimmed;
}

/**
 * Formatiert einen Zeitstempel einheitlich als `DD-MM-YYYY HH:mm` (z. B. `14-08-2026 20:15`).
 */
export function formatDateTimeDMY(value?: string | Date | null, fallback = "–"): string {
  if (value === null || value === undefined || value === "") return fallback;
  const parsed = value instanceof Date ? value : new Date(value.trim());
  if (Number.isNaN(parsed.getTime())) {
    const asDate = formatDateDMY(typeof value === "string" ? value : null);
    return asDate || (typeof value === "string" ? value : fallback);
  }
  const datePart = `${pad2(parsed.getDate())}-${pad2(parsed.getMonth() + 1)}-${parsed.getFullYear()}`;
  const timePart = `${pad2(parsed.getHours())}:${pad2(parsed.getMinutes())}`;
  return `${datePart} ${timePart}`;
}

