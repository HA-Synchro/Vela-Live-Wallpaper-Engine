// Shared UI types. These mirror the Rust payloads (serde camelCase).

export type WallpaperKind = 'video' | 'gif' | 'image' | 'web';
export type FitMode = 'cover' | 'contain' | 'stretch';
export type SurfaceState = 'idle' | 'starting' | 'playing' | 'paused' | 'error';
export type Route = 'library' | 'explore' | 'playlists' | 'displays' | 'settings';

export interface PackPropertyOption {
  value: string;
  label: string;
}

export interface PackProperty {
  key: string;
  label: string;
  type: 'range' | 'toggle' | 'color' | 'select';
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  options?: PackPropertyOption[];
  default?: unknown;
}

export interface Wallpaper {
  id: string;
  title: string;
  kind: WallpaperKind;
  dir: string;
  entry: string | null;
  preview: string | null;
  sourceSha256: string | null;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  license: string | null;
  author: string | null;
  favorite: boolean;
  missing: boolean;
  tags: string[];
  bundled: boolean;
  properties: PackProperty[];
  values: Record<string, unknown>;
  network: string[];
  createdAt: number;
  updatedAt: number;
}

export interface DisplayInfo {
  key: string;
  name: string;
  width: number;
  height: number;
  dpi: number;
  scale: number;
  primary: boolean;
  x: number;
  y: number;
}

export interface PlaylistItem {
  wallpaperId: string;
  position: number;
}

export interface Playlist {
  id: string;
  name: string;
  intervalSec: number;
  shuffle: boolean;
  items: PlaylistItem[];
  createdAt: number;
}

export interface Assignment {
  displayKey: string;
  wallpaperId: string | null;
  playlistId: string | null;
  audio: boolean;
  fit: FitMode;
  fpsCap: number;
  looped: boolean;
  updatedAt: number;
}

export interface DisplayOptionsPatch {
  audio?: boolean;
  fit?: FitMode;
  fpsCap?: number;
  looped?: boolean;
}

export interface HostError {
  code: string;
  message: string;
  detail?: string | null;
  retryable: boolean;
}

export interface SurfaceStatus {
  displayKey: string;
  state: SurfaceState;
  reason?: string | null;
  title?: string | null;
  error?: HostError | null;
}

export interface HostState {
  connected: boolean;
  paused: boolean;
  pauseReason: string | null;
  surfaces: SurfaceStatus[];
  lastError?: HostError | null;
}

export interface Settings {
  pauseFullscreen: boolean;
  pauseOnBattery: boolean;
  pauseLocked: boolean;
  pauseRemote: boolean;
  fpsCap: number;
  autostart: boolean;
  muted: boolean;
  volume: number;
  onboardingDone: boolean;
  consentedPacks: string[];
}

export interface Bootstrap {
  wallpapers: Wallpaper[];
  displays: DisplayInfo[];
  playlists: Playlist[];
  assignments: Assignment[];
  settings: Settings;
  host: HostState;
  appVersion: string;
  paused: boolean;
}

export interface WallpaperQuery {
  text?: string;
  kind?: WallpaperKind | 'all';
  favoriteOnly?: boolean;
  sort?: 'recent' | 'title' | 'duration';
  limit?: number;
  offset?: number;
}

export interface WallpaperPatch {
  title?: string;
  favorite?: boolean;
  tags?: string[];
  preview?: string | null;
  missing?: boolean;
}

export interface ImportedItem {
  wallpaper: Wallpaper;
  duplicate: boolean;
}

export interface ImportError {
  path: string;
  code: string;
  message: string;
  detail?: string | null;
}

export interface ImportResult {
  imported: ImportedItem[];
  errors: ImportError[];
}

export interface PlaylistInput {
  id?: string | null;
  name: string;
  intervalSec: number;
  shuffle: boolean;
  items: string[];
}

export interface ApplyResult {
  assignment: Assignment;
  status: SurfaceStatus | null;
}

export interface VelaEvent {
  name: 'library-changed' | 'playlist-changed' | 'display-changed' | 'state-changed' | 'settings-changed' | 'toast';
  payload: Record<string, unknown>;
}

export const KIND_LABEL: Record<WallpaperKind, string> = {
  video: 'Video',
  gif: 'GIF',
  image: 'Image',
  web: 'Web',
};

export const DEFAULT_SETTINGS: Settings = {
  pauseFullscreen: true,
  pauseOnBattery: true,
  pauseLocked: true,
  pauseRemote: true,
  fpsCap: 30,
  autostart: false,
  muted: false,
  volume: 1,
  onboardingDone: false,
  consentedPacks: [],
};
