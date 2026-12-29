// Library filter and sort logic. Pure functions, covered by unit tests.

import type { Wallpaper, WallpaperKind, WallpaperQuery } from './types';

export interface LibraryFilterState {
  text: string;
  kind: WallpaperKind | 'all';
  favoriteOnly: boolean;
  sort: 'recent' | 'title' | 'duration';
}

export const INITIAL_FILTER: LibraryFilterState = {
  text: '',
  kind: 'all',
  favoriteOnly: false,
  sort: 'recent',
};

function normalized(text: string): string {
  return text.trim().toLowerCase();
}

export function matchesFilter(wallpaper: Wallpaper, query: WallpaperQuery): boolean {
  if (query.favoriteOnly && !wallpaper.favorite) return false;
  if (query.kind && query.kind !== 'all' && wallpaper.kind !== query.kind) return false;
  const text = normalized(query.text ?? '');
  if (!text) return true;
  const haystack = [wallpaper.title, wallpaper.kind, wallpaper.author ?? '', ...wallpaper.tags]
    .join(' ')
    .toLowerCase();
  return text.split(/\s+/).every((word) => haystack.includes(word));
}

export function sortWallpapers(list: Wallpaper[], sort: WallpaperQuery['sort']): Wallpaper[] {
  const copy = [...list];
  switch (sort ?? 'recent') {
    case 'title':
      copy.sort((a, b) => a.title.localeCompare(b.title, undefined, { sensitivity: 'base' }));
      break;
    case 'duration':
      copy.sort((a, b) => (b.durationMs ?? 0) - (a.durationMs ?? 0) || a.title.localeCompare(b.title));
      break;
    case 'recent':
    default:
      copy.sort((a, b) => b.createdAt - a.createdAt || a.title.localeCompare(b.title));
      break;
  }
  return copy;
}

export function filterWallpapers(list: Wallpaper[], query: WallpaperQuery): Wallpaper[] {
  return sortWallpapers(
    list.filter((w) => matchesFilter(w, query)),
    query.sort,
  );
}

/** Reduce a filter patch into the next filter state; unknown keys are ignored. */
export function applyFilterPatch(
  state: LibraryFilterState,
  patch: Partial<LibraryFilterState>,
): LibraryFilterState {
  return {
    text: patch.text !== undefined ? patch.text : state.text,
    kind: patch.kind !== undefined ? patch.kind : state.kind,
    favoriteOnly: patch.favoriteOnly !== undefined ? patch.favoriteOnly : state.favoriteOnly,
    sort: patch.sort !== undefined ? patch.sort : state.sort,
  };
}

export function countFavorites(list: Wallpaper[]): number {
  return list.reduce((sum, w) => sum + (w.favorite ? 1 : 0), 0);
}
