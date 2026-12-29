import { describe, expect, it } from 'vitest';

import { describeFacts, formatBytes, formatDuration, formatFps, formatInterval, formatRelative, formatScale, formatSpeed, pluralize } from './format';

describe('formatDuration', () => {
  it('pads minutes and seconds', () => {
    expect(formatDuration(72_000)).toBe('01:12');
    expect(formatDuration(48_000)).toBe('00:48');
    expect(formatDuration(0)).toBe('00:00');
  });

  it('adds hours only when needed', () => {
    expect(formatDuration(3_723_000)).toBe('1:02:03');
  });

  it('handles missing values', () => {
    expect(formatDuration(null)).toBe('0:00');
    expect(formatDuration(undefined)).toBe('0:00');
    expect(formatDuration(-5)).toBe('0:00');
    expect(formatDuration(Number.NaN)).toBe('0:00');
  });
});

describe('formatBytes', () => {
  it('uses sensible units', () => {
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(6_500_000)).toBe('6.2 MB');
    expect(formatBytes(2_147_483_648)).toBe('2.0 GB');
    expect(formatBytes(0)).toBe('0 MB');
  });
});

describe('formatInterval', () => {
  it('shows minutes under an hour', () => {
    expect(formatInterval(300)).toBe('5 min');
    expect(formatInterval(900)).toBe('15 min');
    expect(formatInterval(3540)).toBe('59 min');
  });

  it('shows hours and minutes from an hour up', () => {
    expect(formatInterval(3600)).toBe('1 h');
    expect(formatInterval(5400)).toBe('1 h 30 min');
    expect(formatInterval(86_400)).toBe('24 h');
  });
});

describe('small formatters', () => {
  it('formats speed, fps and scale', () => {
    expect(formatSpeed(1)).toBe('1.00×');
    expect(formatSpeed(0.25)).toBe('0.25×');
    expect(formatFps(30)).toBe('30 FPS');
    expect(formatScale(1.5)).toBe('150%');
  });

  it('formats relative time', () => {
    const now = 1_000_000_000;
    expect(formatRelative(now - 5_000, now)).toBe('just now');
    expect(formatRelative(now - 5 * 60_000, now)).toBe('5 min ago');
    expect(formatRelative(now - 3 * 3_600_000, now)).toBe('3 h ago');
    expect(formatRelative(now - 24 * 3_600_000, now)).toBe('yesterday');
    expect(formatRelative(now - 5 * 86_400_000, now)).toBe('5 days ago');
  });

  it('pluralizes', () => {
    expect(pluralize(1, 'wallpaper')).toBe('1 wallpaper');
    expect(pluralize(3, 'wallpaper')).toBe('3 wallpapers');
    expect(pluralize(1, 'property')).toBe('1 property');
  });
});

describe('describeFacts', () => {
  it('describes web packs by property count', () => {
    expect(describeFacts({ kind: 'web', propertyCount: 3 })).toBe('Interactive web · 3 properties');
    expect(describeFacts({ kind: 'web', propertyCount: 1 })).toBe('Interactive web · 1 property');
  });

  it('describes media by size and duration', () => {
    expect(describeFacts({ kind: 'video', width: 3840, height: 2160, durationMs: 72_000 })).toBe(
      '3840 × 2160 · 01:12',
    );
    expect(describeFacts({ kind: 'image', width: 2560, height: 1440 })).toBe('2560 × 1440');
  });
});
