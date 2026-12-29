import { describe, expect, it } from 'vitest';

import { applyFilterPatch, countFavorites, filterWallpapers, INITIAL_FILTER, matchesFilter, sortWallpapers } from './libraryFilter';
import type { Wallpaper } from './types';

function wallpaper(overrides: Partial<Wallpaper> & { id: string; title: string }): Wallpaper {
  return {
    kind: 'web',
    dir: `library/${overrides.id}`,
    entry: 'index.html',
    preview: 'preview.webp',
    sourceSha256: null,
    width: 1920,
    height: 1080,
    durationMs: null,
    license: 'CC0-1.0',
    author: 'Vela Studio',
    favorite: false,
    missing: false,
    tags: [],
    bundled: true,
    properties: [],
    values: {},
    network: [],
    createdAt: 1_000,
    updatedAt: 1_000,
    ...overrides,
  };
}

const LIST: Wallpaper[] = [
  wallpaper({ id: 'aurora-drift', title: 'Aurora Drift', tags: ['gradient', 'night'], createdAt: 300, favorite: true, properties: [{ key: 'speed', label: 'Speed', type: 'range' }] }),
  wallpaper({ id: 'neon-tide', title: 'Neon Tide', kind: 'video', tags: ['ocean'], createdAt: 200, durationMs: 72_000 }),
  wallpaper({ id: 'paper-kites', title: 'Paper Kites', kind: 'image', tags: ['sky', 'warm'], createdAt: 100, favorite: true }),
];

describe('library filter', () => {
  it('returns everything with an empty query', () => {
    expect(filterWallpapers(LIST, {})).toHaveLength(3);
  });

  it('searches title, kind and tags case-insensitively', () => {
    expect(filterWallpapers(LIST, { text: 'aurora' }).map((w) => w.id)).toEqual(['aurora-drift']);
    expect(filterWallpapers(LIST, { text: 'OCEAN' }).map((w) => w.id)).toEqual(['neon-tide']);
    expect(filterWallpapers(LIST, { text: 'image' }).map((w) => w.id)).toEqual(['paper-kites']);
  });

  it('requires every word to match', () => {
    expect(filterWallpapers(LIST, { text: 'paper warm' }).map((w) => w.id)).toEqual(['paper-kites']);
    expect(filterWallpapers(LIST, { text: 'paper ocean' })).toHaveLength(0);
  });

  it('filters by kind and favorite', () => {
    expect(filterWallpapers(LIST, { kind: 'video' }).map((w) => w.id)).toEqual(['neon-tide']);
    expect(filterWallpapers(LIST, { favoriteOnly: true }).map((w) => w.id).sort()).toEqual(['aurora-drift', 'paper-kites']);
    expect(filterWallpapers(LIST, { kind: 'video', favoriteOnly: true })).toHaveLength(0);
  });

  it('sorts by recent, title and duration', () => {
    expect(sortWallpapers(LIST, 'recent').map((w) => w.id)).toEqual(['aurora-drift', 'neon-tide', 'paper-kites']);
    expect(sortWallpapers(LIST, 'title').map((w) => w.id)).toEqual(['aurora-drift', 'neon-tide', 'paper-kites']);
    const reversed = [...LIST].reverse();
    expect(sortWallpapers(reversed, 'recent').map((w) => w.id)).toEqual(['aurora-drift', 'neon-tide', 'paper-kites']);
    expect(sortWallpapers(LIST, 'duration').map((w) => w.id)).toEqual(['neon-tide', 'aurora-drift', 'paper-kites']);
  });

  it('does not change the input list', () => {
    const copy = [...LIST];
    sortWallpapers(copy, 'duration');
    expect(copy).toEqual(LIST);
  });

  it('matches a single wallpaper', () => {
    expect(matchesFilter(LIST[0], { text: 'night', kind: 'web', favoriteOnly: true })).toBe(true);
    expect(matchesFilter(LIST[0], { kind: 'image' })).toBe(false);
  });

  it('applies a filter patch and ignores unknown keys', () => {
    const next = applyFilterPatch(INITIAL_FILTER, { text: 'rain', kind: 'video' });
    expect(next).toEqual({ text: 'rain', kind: 'video', favoriteOnly: false, sort: 'recent' });
    const again = applyFilterPatch(next, { favoriteOnly: true });
    expect(again.text).toBe('rain');
    expect(again.favoriteOnly).toBe(true);
  });

  it('counts favorites', () => {
    expect(countFavorites(LIST)).toBe(2);
  });
});
