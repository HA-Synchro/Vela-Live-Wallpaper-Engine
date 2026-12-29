// Real Tauri bridge. Every command is typed; errors carry the Core error
// shape and are mapped with toApiError at the call site.
// When the UI runs in a plain browser (`npm run dev:ui`), api is the mock.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';

import { mockApi } from './mockApi';
import type { VelaApi } from './apiTypes';
import type {
  ApplyResult,
  Bootstrap,
  DisplayInfo,
  DisplayOptionsPatch,
  HostState,
  ImportResult,
  Playlist,
  PlaylistInput,
  Settings,
  VelaEvent,
  Wallpaper,
  WallpaperPatch,
  WallpaperQuery,
  Assignment,
} from './types';

const EVENT_NAMES: VelaEvent['name'][] = [
  'library-changed',
  'playlist-changed',
  'display-changed',
  'state-changed',
  'settings-changed',
  'toast',
];

const MEDIA_EXTENSIONS = ['mp4', 'webm', 'gif', 'webp', 'png', 'jpg', 'jpeg', 'zip', 'vela'];

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const tauriApi: VelaApi = {
  mode: 'tauri',

  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  listWallpapers: (query: WallpaperQuery) => invoke<Wallpaper[]>('list_wallpapers', { query }),
  pickImportPaths: async () => {
    const picked = await open({
      title: 'Import wallpapers',
      multiple: true,
      filters: [{ name: 'Wallpapers and packs', extensions: MEDIA_EXTENSIONS }],
    });
    if (!picked) return [];
    return Array.isArray(picked) ? picked : [picked];
  },
  importPaths: (paths: string[]) => invoke<ImportResult>('import_paths', { paths }),
  removeWallpaper: (id: string, deleteFiles: boolean) => invoke<void>('remove_wallpaper', { id, deleteFiles }),
  updateWallpaper: (id: string, patch: WallpaperPatch) => invoke<Wallpaper>('update_wallpaper', { id, patch }),
  setProperty: (id: string, key: string, value: unknown) => invoke<Wallpaper>('set_property', { id, key, value }),
  applyWallpaper: (displayKey: string, id: string) => invoke<ApplyResult>('apply_wallpaper', { displayKey, id }),
  applyPlaylist: (displayKey: string, playlistId: string) =>
    invoke<ApplyResult>('apply_playlist', { displayKey, playlistId }),
  nextWallpaper: (displayKey: string) => invoke<ApplyResult>('next_wallpaper', { displayKey }),
  clearDisplay: (displayKey: string) => invoke<void>('clear_display', { displayKey }),
  updateDisplayOptions: (displayKey: string, patch: DisplayOptionsPatch) =>
    invoke<Assignment>('update_display_options', { displayKey, patch }),
  savePlaylist: (input: PlaylistInput) => invoke<Playlist>('save_playlist', { input }),
  deletePlaylist: (id: string) => invoke<void>('delete_playlist', { id }),
  updateSettings: (patch: Partial<Settings>) => invoke<Settings>('update_settings', { patch }),
  setPaused: (paused: boolean) => invoke<HostState>('set_paused', { paused }),
  exportPack: async (id: string, defaultName: string) => {
    const dest = await save({
      title: 'Export pack',
      defaultPath: defaultName,
      filters: [{ name: 'Vela pack', extensions: ['vela'] }],
    });
    if (!dest) return null;
    return invoke<string>('export_pack', { id, dest });
  },
  detectDisplays: () => invoke<DisplayInfo[]>('detect_displays'),
  locateWallpaper: async (id: string) => {
    const picked = await open({
      title: 'Locate wallpaper file',
      multiple: false,
      filters: [{ name: 'Wallpaper files', extensions: MEDIA_EXTENSIONS }],
    });
    if (!picked || Array.isArray(picked)) return null;
    return invoke<Wallpaper>('locate_wallpaper', { id, path: picked });
  },
  openLogs: () => invoke<void>('open_logs'),
  onEvent: async (callback) => {
    const unlisteners = await Promise.all(
      EVENT_NAMES.map((name) =>
        listen<Record<string, unknown>>(name, (event) => {
          callback({ name, payload: event.payload ?? {} });
        }),
      ),
    );
    return () => {
      for (const unlisten of unlisteners) unlisten();
    };
  },
};

export const api: VelaApi = isTauriRuntime() ? tauriApi : mockApi;
export const isMockMode = api.mode === 'mock';

/** URL for a file inside a wallpaper folder, served by the Tauri preview protocol. */
export function wallpaperAssetUrl(wallpaperId: string, relativePath: string): string {
  const clean = relativePath
    .split('/')
    .filter((part) => part && part !== '.' && part !== '..')
    .map(encodeURIComponent)
    .join('/');
  return `http://vela-preview.localhost/${encodeURIComponent(wallpaperId)}/${clean}`;
}
