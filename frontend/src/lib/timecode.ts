/** Format milliseconds as clean `HH:MM:SS.mmm` using plain unslashed ASCII digits. */
export function formatTimecode(ms: number): string {
  const safe = Math.max(0, Math.round(Number.isFinite(ms) ? ms : 0));
  const hours = Math.floor(safe / 3_600_000);
  const minutes = Math.floor((safe % 3_600_000) / 60_000);
  const seconds = Math.floor((safe % 60_000) / 1000);
  const millis = safe % 1000;
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}.${String(millis).padStart(3, "0")}`;
}

/** Short tick label for timeline rulers (`MM:SS` or `HH:MM:SS` / `MM:SS.m`). */
export function formatTick(ms: number, showMillis: boolean): string {
  const safe = Math.max(0, Math.round(ms));
  const hours = Math.floor(safe / 3_600_000);
  const minutes = Math.floor((safe % 3_600_000) / 60_000);
  const seconds = Math.floor((safe % 60_000) / 1000);
  const millis = safe % 1000;
  const base =
    hours > 0
      ? `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`
      : `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  if (showMillis && millis > 0) {
    return `${base}.${Math.floor(millis / 100)}`;
  }
  return base;
}

/**
 * Parse flexible timecode inputs (`HH:MM:SS.mmm`, `MM:SS`, `SS.mmm`, raw digits
 * from milliseconds upward) into milliseconds. Returns `null` when invalid.
 */
export function parseTimecode(raw: string): number | null {
  const trimmed = raw.trim().replace(",", ".");
  if (!trimmed) {
    return null;
  }

  if (trimmed.includes(":")) {
    const parts = trimmed.split(":");
    if (parts.length < 2 || parts.length > 3) {
      return null;
    }
    const nums = parts.map(Number);
    if (nums.some((n) => !Number.isFinite(n) || n < 0)) {
      return null;
    }
    if (parts.length === 2) {
      const [m = 0, s = 0] = nums;
      return Math.round((m * 60 + s) * 1000);
    }
    const [h = 0, m = 0, s = 0] = nums;
    return Math.round((h * 3600 + m * 60 + s) * 1000);
  }

  if (/^\d+$/.test(trimmed)) {
    const val = Number(trimmed);
    return Number.isFinite(val) ? val : null;
  }

  const secs = Number(trimmed);
  if (Number.isFinite(secs) && secs >= 0) {
    return Math.round(secs * 1000);
  }
  return null;
}

/**
 * Live digit mask for range inputs: strips non-digits and groups right-to-left
 * from milliseconds (`mmm`) -> seconds (`SS`) -> minutes (`MM`) -> hours (`HH`).
 */
export function maskDigitsToTimecode(raw: string): string {
  const digits = raw.replaceAll(/\D/g, "").slice(-9);
  if (!digits) {
    return "";
  }
  if (digits.length <= 3) {
    return digits;
  }
  const ms = digits.slice(-3);
  const rest = digits.slice(0, -3);
  if (rest.length <= 2) {
    return `${rest}.${ms}`;
  }
  const sec = rest.slice(-2);
  const rest2 = rest.slice(0, -2);
  if (rest2.length <= 2) {
    return `${rest2}:${sec}.${ms}`;
  }
  const min = rest2.slice(-2);
  const hr = rest2.slice(0, -2);
  return `${hr}:${min}:${sec}.${ms}`;
}

export function formatBytes(bytes: number): string {
  if (bytes >= 1_073_741_824) {
    return `${(bytes / 1_073_741_824).toFixed(2)} GB`;
  }
  if (bytes >= 1_048_576) {
    return `${(bytes / 1_048_576).toFixed(1)} MB`;
  }
  if (bytes >= 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${bytes} B`;
}

export function isRectActiveAt(
  rect: { start_ms?: number | null; end_ms?: number | null },
  atMs: number,
): boolean {
  const start = rect.start_ms ?? null;
  const end = rect.end_ms ?? null;
  if (start !== null && atMs < start) {
    return false;
  }
  if (end !== null && atMs >= end) {
    return false;
  }
  return true;
}

export function hexToRgbNorm(hex: string): [number, number, number] {
  const clean = hex.trim().replace("#", "");
  if (clean.length === 3) {
    const r = Number.parseInt((clean[0] ?? "1") + (clean[0] ?? "1"), 16);
    const g = Number.parseInt((clean[1] ?? "1") + (clean[1] ?? "1"), 16);
    const b = Number.parseInt((clean[2] ?? "1") + (clean[2] ?? "1"), 16);
    return [r / 255, g / 255, b / 255];
  }
  if (clean.length === 6) {
    const r = Number.parseInt(clean.slice(0, 2), 16);
    const g = Number.parseInt(clean.slice(2, 4), 16);
    const b = Number.parseInt(clean.slice(4, 6), 16);
    if ([r, g, b].every(Number.isFinite)) {
      return [r / 255, g / 255, b / 255];
    }
  }
  return [0.075, 0.082, 0.098];
}
