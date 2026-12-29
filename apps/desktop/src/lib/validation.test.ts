import { describe, expect, it } from 'vitest';

import { isValidFpsCap, MAX_INTERVAL_SEC, MIN_INTERVAL_SEC, sanitizePropertyValue, validatePlaylistInput } from './validation';
import type { PackProperty } from './types';

const RANGE: PackProperty = { key: 'speed', label: 'Flow speed', type: 'range', min: 0.25, max: 2, step: 0.05, default: 1 };
const COLOR: PackProperty = { key: 'accent', label: 'Accent', type: 'color', default: '#7C6CFF' };
const TOGGLE: PackProperty = { key: 'bloom', label: 'Glow', type: 'toggle', default: true };
const SELECT: PackProperty = {
  key: 'palette',
  label: 'Palette',
  type: 'select',
  default: 'violet-cyan',
  options: [
    { value: 'violet-cyan', label: 'Violet and cyan' },
    { value: 'sunset', label: 'Sunset' },
  ],
};

describe('playlist validation', () => {
  const valid = { name: 'Evening Flow', intervalSec: 900, shuffle: false, items: ['aurora-drift'] };

  it('accepts a valid playlist', () => {
    expect(validatePlaylistInput(valid)).toEqual({ ok: true, errors: [] });
  });

  it('rejects an empty name', () => {
    const result = validatePlaylistInput({ ...valid, name: '   ' });
    expect(result.ok).toBe(false);
    expect(result.errors[0]).toMatch(/name/i);
  });

  it('rejects a playlist with no wallpapers', () => {
    const result = validatePlaylistInput({ ...valid, items: [] });
    expect(result.ok).toBe(false);
    expect(result.errors.some((e) => /at least one/i.test(e))).toBe(true);
  });

  it('rejects duplicate wallpapers', () => {
    const result = validatePlaylistInput({ ...valid, items: ['a', 'a'] });
    expect(result.ok).toBe(false);
  });

  it('enforces the 1 minute to 24 hour interval, in whole minutes', () => {
    expect(validatePlaylistInput({ ...valid, intervalSec: MIN_INTERVAL_SEC }).ok).toBe(true);
    expect(validatePlaylistInput({ ...valid, intervalSec: MAX_INTERVAL_SEC }).ok).toBe(true);
    expect(validatePlaylistInput({ ...valid, intervalSec: 59 }).ok).toBe(false);
    expect(validatePlaylistInput({ ...valid, intervalSec: 86_401 }).ok).toBe(false);
    expect(validatePlaylistInput({ ...valid, intervalSec: 90 }).ok).toBe(false);
    expect(validatePlaylistInput({ ...valid, intervalSec: Number.NaN }).ok).toBe(false);
  });

  it('accepts only 15, 30 and 60 FPS caps', () => {
    expect(isValidFpsCap(15)).toBe(true);
    expect(isValidFpsCap(30)).toBe(true);
    expect(isValidFpsCap(60)).toBe(true);
    expect(isValidFpsCap(45)).toBe(false);
  });
});

describe('sanitizePropertyValue', () => {
  it('clamps and steps a range value', () => {
    expect(sanitizePropertyValue(RANGE, 5)).toBe(2);
    expect(sanitizePropertyValue(RANGE, 0)).toBe(0.25);
    expect(sanitizePropertyValue(RANGE, 1.03)).toBe(1.05);
    expect(sanitizePropertyValue(RANGE, 'not a number')).toBe(1);
  });

  it('keeps a boolean toggle', () => {
    expect(sanitizePropertyValue(TOGGLE, false)).toBe(false);
    expect(sanitizePropertyValue(TOGGLE, 'true')).toBe(true);
  });

  it('accepts only hex colors and normalizes case', () => {
    expect(sanitizePropertyValue(COLOR, '#aabbcc')).toBe('#AABBCC');
    expect(sanitizePropertyValue(COLOR, 'red')).toBe('#7C6CFF');
    expect(sanitizePropertyValue(COLOR, 'url(javascript:1)')).toBe('#7C6CFF');
  });

  it('falls back to the first option for an unknown select value', () => {
    expect(sanitizePropertyValue(SELECT, 'sunset')).toBe('sunset');
    expect(sanitizePropertyValue(SELECT, 'evil')).toBe('violet-cyan');
  });

  it('returns null for an unsupported property type', () => {
    const weird = { key: 'x', label: 'X', type: 'script' } as unknown as PackProperty;
    expect(sanitizePropertyValue(weird, 'anything')).toBeNull();
  });
});
