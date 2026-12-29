// Formatters used across the UI. Pure functions so they are easy to test.

/** 72000 -> "01:12", 3723000 -> "1:02:03" */
export function formatDuration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || !Number.isFinite(ms) || ms < 0) return '0:00';
  const total = Math.round(ms / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  const pad = (n: number) => n.toString().padStart(2, '0');
  if (hours > 0) return `${hours}:${pad(minutes)}:${pad(seconds)}`;
  return `${pad(minutes)}:${pad(seconds)}`;
}

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || !Number.isFinite(bytes) || bytes <= 0) return '0 MB';
  const units = ['B', 'KB', 'MB', 'GB'];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = value >= 100 || unit === 0 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

/** Rotation interval in human words: 900 -> "15 min", 3600 -> "1 h", 5400 -> "1 h 30 min". */
export function formatInterval(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return '0 min';
  const totalMinutes = Math.round(seconds / 60);
  if (totalMinutes < 60) return `${totalMinutes} min`;
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  return minutes === 0 ? `${hours} h` : `${hours} h ${minutes} min`;
}

/** 1 -> "1.00×", 0.25 -> "0.25×" */
export function formatSpeed(value: number): string {
  if (!Number.isFinite(value)) return '1.00×';
  return `${value.toFixed(2)}×`;
}

export function formatFps(fps: number): string {
  return `${Math.round(fps)} FPS`;
}

export function formatScale(scale: number): string {
  return `${Math.round(scale * 100)}%`;
}

export function formatRelative(ms: number, now: number = Date.now()): string {
  const diff = Math.max(0, now - ms);
  const seconds = Math.floor(diff / 1000);
  if (seconds < 45) return 'just now';
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${Math.max(1, minutes)} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? 'yesterday' : `${days} days ago`;
}

export function pluralize(count: number, one: string, many: string = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** Short facts line for a wallpaper card or inspector header. */
export function describeFacts(input: {
  kind: string;
  width?: number | null;
  height?: number | null;
  durationMs?: number | null;
  propertyCount?: number;
  bundled?: boolean;
}): string {
  const parts: string[] = [];
  if (input.kind === 'web') {
    parts.push('Interactive web');
    if (input.propertyCount) parts.push(`${input.propertyCount} ${input.propertyCount === 1 ? 'property' : 'properties'}`);
  } else if (input.width && input.height) {
    parts.push(`${input.width} × ${input.height}`);
  }
  if (input.durationMs && input.durationMs > 0) parts.push(formatDuration(input.durationMs));
  return parts.join(' · ');
}
