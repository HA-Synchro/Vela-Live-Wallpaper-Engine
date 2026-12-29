// Form and property validation. Pure functions, covered by unit tests.

import type { PackProperty, PlaylistInput } from './types';

export const MIN_INTERVAL_SEC = 60;
export const MAX_INTERVAL_SEC = 86_400;
export const FPS_CAPS = [15, 30, 60] as const;

export interface ValidationResult {
  ok: boolean;
  errors: string[];
}

export function validatePlaylistInput(input: PlaylistInput): ValidationResult {
  const errors: string[] = [];
  const name = input.name.trim();
  if (!name) errors.push('Give the playlist a name.');
  if (name.length > 80) errors.push('Keep the name under 80 characters.');
  if (!Number.isFinite(input.intervalSec) || input.intervalSec < MIN_INTERVAL_SEC || input.intervalSec > MAX_INTERVAL_SEC) {
    errors.push('Rotation must be between 1 minute and 24 hours.');
  }
  if (input.intervalSec % 60 !== 0) errors.push('Rotation must be a whole number of minutes.');
  if (input.items.length === 0) errors.push('Add at least one wallpaper.');
  const ids = input.items;
  if (new Set(ids).size !== ids.length) errors.push('Each wallpaper can appear only once.');
  return { ok: errors.length === 0, errors };
}

export function isValidFpsCap(value: number): boolean {
  return (FPS_CAPS as readonly number[]).includes(value);
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function isColor(value: unknown): boolean {
  return typeof value === 'string' && /^#[0-9a-fA-F]{6}$/.test(value);
}

/**
 * Validate and normalize a pack property value against its manifest entry.
 * Returns the clean value, or null if the property type is unsupported.
 */
export function sanitizePropertyValue(property: PackProperty, value: unknown): unknown {
  switch (property.type) {
    case 'range': {
      const min = typeof property.min === 'number' ? property.min : 0;
      const max = typeof property.max === 'number' ? property.max : 1;
      const step = typeof property.step === 'number' && property.step > 0 ? property.step : 0.01;
      const numeric = typeof value === 'number' ? value : Number(value);
      if (!Number.isFinite(numeric)) return property.default ?? min;
      const stepped = Math.round((clamp(numeric, min, max) - min) / step) * step + min;
      const decimals = Math.max(0, Math.min(6, (step.toString().split('.')[1] ?? '').length));
      return Number(clamp(stepped, min, max).toFixed(decimals));
    }
    case 'toggle':
      return typeof value === 'boolean' ? value : value === 'true';
    case 'color':
      return isColor(value) ? (value as string).toUpperCase() : (property.default ?? '#7C6CFF');
    case 'select': {
      const options = property.options ?? [];
      const match = options.find((o) => o.value === value);
      if (match) return match.value;
      return options[0]?.value ?? property.default ?? '';
    }
    default:
      return null;
  }
}
