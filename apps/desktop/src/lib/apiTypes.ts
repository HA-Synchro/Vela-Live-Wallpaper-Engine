// The typed surface between the UI and Core. Both the Tauri bridge (api.ts)
// and the browser mock (mockApi.ts) implement the same interface.

import type {
  ApplyResult,
  Assignment,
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
} from './types';

export type {
  ApplyResult,
  Assignment,
  Bootstrap,
  DisplayInfo,
  DisplayOptionsPatch,
  HostError,
  HostState,
  ImportError,
  ImportedItem,
  ImportResult,
  PackProperty,
  PackPropertyOption,
  Playlist,
  PlaylistInput,
  PlaylistItem,
  Settings,
  SurfaceState,
  SurfaceStatus,
  VelaEvent,
  Wallpaper,
  WallpaperKind,
  WallpaperPatch,
  WallpaperQuery,
} from './types';

export interface VelaApi {
  readonly mode: 'tauri' | 'mock';
  bootstrap(): Promise<Bootstrap>;
  listWallpapers(query: WallpaperQuery): Promise<Wallpaper[]>;
  /** Open the native file picker. Returns [] when the user cancels. */
  pickImportPaths(): Promise<string[]>;
  importPaths(paths: string[]): Promise<ImportResult>;
  removeWallpaper(id: string, deleteFiles: boolean): Promise<void>;
  updateWallpaper(id: string, patch: WallpaperPatch): Promise<Wallpaper>;
  setProperty(id: string, key: string, value: unknown): Promise<Wallpaper>;
  applyWallpaper(displayKey: string, id: string): Promise<ApplyResult>;
  applyPlaylist(displayKey: string, playlistId: string): Promise<ApplyResult>;
  nextWallpaper(displayKey: string): Promise<ApplyResult>;
  clearDisplay(displayKey: string): Promise<void>;
  /** Change fit, audio, loop or FPS cap for one display. */
  updateDisplayOptions(displayKey: string, patch: DisplayOptionsPatch): Promise<Assignment>;
  savePlaylist(input: PlaylistInput): Promise<Playlist>;
  deletePlaylist(id: string): Promise<void>;
  updateSettings(patch: Partial<Settings>): Promise<Settings>;
  setPaused(paused: boolean): Promise<HostState>;
  /** Ask for a destination, then export. Returns the written path or null. */
  exportPack(id: string, defaultName: string): Promise<string | null>;
  detectDisplays(): Promise<DisplayInfo[]>;
  /** Ask for a replacement file for a missing wallpaper, then re-link it. */
  locateWallpaper(id: string): Promise<Wallpaper | null>;
  openLogs(): Promise<void>;
  onEvent(callback: (event: VelaEvent) => void): Promise<() => void>;
}

// Compile-time check that every shared type is reachable from this module.
export type ApiTypeCheck = [ApplyResult, HostState, ImportResult, VelaEvent];
