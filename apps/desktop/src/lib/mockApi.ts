// In-browser mock of the Core API. Used by `npm run dev:ui` so visual work
// needs no Windows APIs, no Rust and no Tauri window.
// The shapes are identical to the real Core payloads.

import { SAMPLES } from './samples';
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
  SurfaceStatus,
  VelaApi,
  VelaEvent,
  Wallpaper,
  WallpaperPatch,
  WallpaperQuery,
} from './apiTypes';
import { filterWallpapers } from './libraryFilter';
import { sanitizePropertyValue } from './validation';

const now = Date.now();

function buildWallpapers(): Wallpaper[] {
  return SAMPLES.map((s, i) => ({
    id: s.id,
    title: s.title,
    kind: s.kind,
    dir: `library/${s.id}`,
    entry: 'index.html',
    preview: 'preview.webp',
    sourceSha256: `mock-${s.id}`,
    width: s.width,
    height: s.height,
    durationMs: null,
    license: s.license,
    author: s.author,
    favorite: ['aurora-drift', 'slow-orbit', 'rain-on-glass', 'paper-kites', 'deep-forest', 'star-dust'].includes(s.id),
    missing: false,
    tags: s.tags,
    bundled: true,
    properties: s.properties,
    values: { ...s.values },
    network: [],
    createdAt: now - (SAMPLES.length - i) * 86_400_000,
    updatedAt: now - (SAMPLES.length - i) * 3_600_000,
  }));
}

const DISPLAYS: DisplayInfo[] = [
  { key: 'displays-1', name: 'Display 1', width: 2560, height: 1440, dpi: 144, scale: 1.5, primary: true, x: 0, y: 0 },
  { key: 'displays-2', name: 'Display 2', width: 1920, height: 1080, dpi: 96, scale: 1, primary: false, x: 2560, y: 180 },
];

const DEFAULT_SETTINGS: Settings = {
  pauseFullscreen: true,
  pauseOnBattery: true,
  pauseLocked: true,
  pauseRemote: true,
  fpsCap: 30,
  autostart: false,
  muted: false,
  volume: 1,
  onboardingDone: true,
  consentedPacks: [],
};

interface MockState {
  wallpapers: Wallpaper[];
  playlists: Playlist[];
  assignments: Assignment[];
  settings: Settings;
  displays: DisplayInfo[];
  host: HostState;
  sessionPaused: boolean;
  lastDisplayKey: string | null;
  listeners: Set<(e: VelaEvent) => void>;
}

const state: MockState = {
  wallpapers: buildWallpapers(),
  playlists: [
    {
      id: 'pl-evening',
      name: 'Evening Flow',
      intervalSec: 900,
      shuffle: false,
      createdAt: now - 5 * 86_400_000,
      items: [
        { wallpaperId: 'slow-orbit', position: 0 },
        { wallpaperId: 'aurora-drift', position: 1 },
        { wallpaperId: 'rain-on-glass', position: 2 },
        { wallpaperId: 'midnight-clock', position: 3 },
        { wallpaperId: 'star-dust', position: 4 },
      ],
    },
    {
      id: 'pl-morning',
      name: 'Morning Calm',
      intervalSec: 3600,
      shuffle: true,
      createdAt: now - 2 * 86_400_000,
      items: [
        { wallpaperId: 'paper-kites', position: 0 },
        { wallpaperId: 'deep-forest', position: 1 },
      ],
    },
  ],
  assignments: [
    {
      displayKey: 'displays-1',
      wallpaperId: 'aurora-drift',
      playlistId: null,
      audio: false,
      fit: 'cover',
      fpsCap: 30,
      looped: true,
      updatedAt: now - 60_000,
    },
    {
      displayKey: 'displays-2',
      wallpaperId: 'rain-on-glass',
      playlistId: null,
      audio: false,
      fit: 'cover',
      fpsCap: 30,
      looped: true,
      updatedAt: now - 3_600_000,
    },
  ],
  settings: { ...DEFAULT_SETTINGS },
  displays: DISPLAYS,
  host: {
    connected: true,
    paused: false,
    pauseReason: null,
    surfaces: [
      { displayKey: 'displays-1', state: 'playing', title: 'Aurora Drift', reason: null, error: null },
      { displayKey: 'displays-2', state: 'paused', title: 'Rain on Glass', reason: 'user', error: null },
    ],
    lastError: null,
  },
  sessionPaused: false,
  lastDisplayKey: 'displays-1',
  listeners: new Set(),
};

function emit(name: VelaEvent['name'], payload: Record<string, unknown> = {}): void {
  for (const listener of state.listeners) listener({ name, payload });
}

const delay = (ms = 90) => new Promise<void>((resolve) => setTimeout(resolve, ms));

function randomId(prefix: string): string {
  return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
}

function statusFor(displayKey: string): SurfaceStatus | null {
  return state.host.surfaces.find((s) => s.displayKey === displayKey) ?? null;
}

function setSurface(displayKey: string, patch: Partial<SurfaceStatus>): void {
  const existing = statusFor(displayKey);
  const next: SurfaceStatus = { displayKey, state: 'idle', ...(existing ?? {}), ...patch };
  state.host.surfaces = [...state.host.surfaces.filter((s) => s.displayKey !== displayKey), next];
  emit('state-changed', { surface: next, paused: state.host.paused, reason: state.host.pauseReason });
}

function mockBootstrap(): Bootstrap {
  return {
    wallpapers: state.wallpapers.map((w) => ({ ...w, values: { ...w.values } })),
    displays: state.displays,
    playlists: state.playlists,
    assignments: state.assignments,
    settings: state.settings,
    host: state.host,
    appVersion: '1.0.0-dev',
    paused: state.sessionPaused,
  };
}

async function applyToDisplay(displayKey: string, wallpaper: Wallpaper): Promise<ApplyResult> {
  const display = state.displays.find((d) => d.key === displayKey);
  if (!display) {
    throw { code: 'UNKNOWN_DISPLAY', message: 'That display is not connected.', detail: 'Click Detect again.', retryable: true };
  }
  const existing = state.assignments.find((a) => a.displayKey === displayKey);
  const assignment: Assignment = {
    displayKey,
    wallpaperId: wallpaper.id,
    playlistId: null,
    audio: existing?.audio ?? false,
    fit: existing?.fit ?? 'cover',
    fpsCap: state.settings.fpsCap,
    looped: existing?.looped ?? true,
    updatedAt: Date.now(),
  };
  state.assignments = [...state.assignments.filter((a) => a.displayKey !== displayKey), assignment];
  state.lastDisplayKey = displayKey;
  setSurface(displayKey, { state: 'starting', title: wallpaper.title, reason: null, error: null });
  await delay(160);
  setSurface(displayKey, { state: state.sessionPaused ? 'paused' : 'playing', title: wallpaper.title, reason: state.sessionPaused ? 'user' : null, error: null });
  emit('display-changed', { displayKey });
  return { assignment, status: statusFor(displayKey) };
}

export const mockApi: VelaApi = {
  mode: 'mock',

  async bootstrap() {
    await delay(60);
    return mockBootstrap();
  },

  async listWallpapers(query: WallpaperQuery = {}) {
    return filterWallpapers(state.wallpapers, query).map((w) => ({ ...w }));
  },

  async pickImportPaths() {
    // No native picker in the browser. Import one fresh demo pack.
    return ['demo-sunrise.webm'];
  },

  async importPaths(paths: string[]): Promise<ImportResult> {
    await delay(300);
    const result: ImportResult = { imported: [], errors: [] };
    for (const path of paths) {
      const base = path.split(/[\\/]/).pop() ?? path;
      const title = base.replace(/\.[^.]+$/, '').replace(/[-_]+/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase()) || 'Untitled';
      const ext = (base.match(/\.([^.]+)$/)?.[1] ?? '').toLowerCase();
      const kind = ext === 'mp4' || ext === 'webm' ? 'video' : ext === 'gif' ? 'gif' : ext === 'webp' && /anim/i.test(base) ? 'gif' : 'image';
      const existing = state.wallpapers.find((w) => w.title.toLowerCase() === title.toLowerCase());
      if (existing) {
        result.imported.push({ wallpaper: existing, duplicate: true });
        continue;
      }
      const wallpaper: Wallpaper = {
        id: randomId('wp'),
        title,
        kind,
        dir: `library/${randomId('wp')}`,
        entry: ext,
        preview: null,
        sourceSha256: randomId('sha'),
        width: kind === 'video' ? 1920 : 2560,
        height: kind === 'video' ? 1080 : 1440,
        durationMs: kind === 'video' ? 48_000 : null,
        license: null,
        author: null,
        favorite: false,
        missing: false,
        tags: [],
        bundled: false,
        properties: [],
        values: {},
        network: [],
        createdAt: Date.now(),
        updatedAt: Date.now(),
      };
      state.wallpapers = [...state.wallpapers, wallpaper];
      result.imported.push({ wallpaper, duplicate: false });
    }
    emit('library-changed', {});
    return result;
  },

  async removeWallpaper(id: string) {
    await delay(120);
    state.wallpapers = state.wallpapers.filter((w) => w.id !== id);
    state.assignments = state.assignments.map((a) =>
      a.wallpaperId === id ? { ...a, wallpaperId: null, playlistId: null } : a,
    );
    state.playlists = state.playlists.map((p) => ({
      ...p,
      items: p.items.filter((i) => i.wallpaperId !== id).map((i, index) => ({ ...i, position: index })),
    }));
    state.host.surfaces = state.host.surfaces.filter((s) => {
      const a = state.assignments.find((x) => x.displayKey === s.displayKey);
      return a?.wallpaperId != null || a?.playlistId != null;
    });
    emit('library-changed', {});
    emit('playlist-changed', {});
  },

  async updateWallpaper(id: string, patch: WallpaperPatch) {
    const target = state.wallpapers.find((w) => w.id === id);
    if (!target) throw { code: 'NOT_FOUND', message: 'Wallpaper not found.', detail: null, retryable: false };
    const next: Wallpaper = {
      ...target,
      title: patch.title !== undefined ? patch.title : target.title,
      favorite: patch.favorite !== undefined ? patch.favorite : target.favorite,
      tags: patch.tags !== undefined ? patch.tags : target.tags,
      preview: patch.preview !== undefined ? patch.preview : target.preview,
      missing: patch.missing !== undefined ? patch.missing : target.missing,
      updatedAt: Date.now(),
    };
    state.wallpapers = state.wallpapers.map((w) => (w.id === id ? next : w));
    emit('library-changed', { id });
    return next;
  },

  async setProperty(id: string, key: string, value: unknown) {
    const target = state.wallpapers.find((w) => w.id === id);
    if (!target) throw { code: 'NOT_FOUND', message: 'Wallpaper not found.', detail: null, retryable: false };
    const property = target.properties.find((p) => p.key === key);
    if (!property) throw { code: 'UNKNOWN_PROPERTY', message: 'That control is not part of this pack.', detail: null, retryable: false };
    const clean = sanitizePropertyValue(property, value);
    const next = { ...target, values: { ...target.values, [key]: clean }, updatedAt: Date.now() };
    state.wallpapers = state.wallpapers.map((w) => (w.id === id ? next : w));
    emit('library-changed', { id });
    return next;
  },

  async applyWallpaper(displayKey: string, id: string) {
    const wallpaper = state.wallpapers.find((w) => w.id === id);
    if (!wallpaper) throw { code: 'NOT_FOUND', message: 'Wallpaper not found.', detail: null, retryable: false };
    return applyToDisplay(displayKey, wallpaper);
  },

  async applyPlaylist(displayKey: string, playlistId: string) {
    const playlist = state.playlists.find((p) => p.id === playlistId);
    if (!playlist) throw { code: 'NOT_FOUND', message: 'Playlist not found.', detail: null, retryable: false };
    const first = playlist.items[0] && state.wallpapers.find((w) => w.id === playlist.items[0].wallpaperId);
    if (!first) throw { code: 'EMPTY_PLAYLIST', message: 'This playlist has no wallpapers.', detail: 'Add one in Playlists.', retryable: false };
    const result = await applyToDisplay(displayKey, first);
    const existing = state.assignments.find((a) => a.displayKey === displayKey)!;
    const assignment: Assignment = { ...existing, wallpaperId: null, playlistId, updatedAt: Date.now() };
    state.assignments = state.assignments.map((a) => (a.displayKey === displayKey ? assignment : a));
    return { assignment, status: result.status };
  },

  async nextWallpaper(displayKey: string) {
    const assignment = state.assignments.find((a) => a.displayKey === displayKey);
    if (!assignment?.playlistId) throw { code: 'NO_PLAYLIST', message: 'No playlist is assigned to this display.', detail: null, retryable: false };
    const playlist = state.playlists.find((p) => p.id === assignment.playlistId);
    if (!playlist || playlist.items.length === 0) throw { code: 'EMPTY_PLAYLIST', message: 'This playlist has no wallpapers.', detail: null, retryable: false };
    const currentIndex = playlist.items.findIndex((i) => i.wallpaperId === assignment.wallpaperId);
    const nextIndex = playlist.shuffle && playlist.items.length > 1 ? (currentIndex + 1 + Math.floor(Math.random() * (playlist.items.length - 1))) % playlist.items.length : (currentIndex + 1) % playlist.items.length;
    const nextItem = playlist.items[(nextIndex + playlist.items.length) % playlist.items.length];
    const wallpaper = state.wallpapers.find((w) => w.id === nextItem.wallpaperId);
    if (!wallpaper) throw { code: 'NOT_FOUND', message: 'The next wallpaper is missing.', detail: null, retryable: false };
    const index = state.assignments.findIndex((a) => a.displayKey === displayKey);
    state.assignments[index] = { ...assignment, wallpaperId: wallpaper.id, updatedAt: Date.now() };
    setSurface(displayKey, { state: 'playing', title: wallpaper.title, reason: null });
    return { assignment: state.assignments[index], status: statusFor(displayKey) };
  },

  async clearDisplay(displayKey: string) {
    await delay(100);
    state.assignments = state.assignments.map((a) =>
      a.displayKey === displayKey ? { ...a, wallpaperId: null, playlistId: null, updatedAt: Date.now() } : a,
    );
    state.host.surfaces = state.host.surfaces.filter((s) => s.displayKey !== displayKey);
    emit('display-changed', { displayKey });
  },

  async updateDisplayOptions(displayKey: string, patch: DisplayOptionsPatch) {
    await delay(60);
    const existing = state.assignments.find((a) => a.displayKey === displayKey);
    if (!existing) {
      throw { code: 'UNKNOWN_DISPLAY', message: 'That display has no assignment yet.', detail: null, retryable: false };
    }
    const next: Assignment = {
      ...existing,
      audio: patch.audio !== undefined ? patch.audio : existing.audio,
      fit: patch.fit !== undefined ? patch.fit : existing.fit,
      fpsCap: patch.fpsCap !== undefined ? patch.fpsCap : existing.fpsCap,
      looped: patch.looped !== undefined ? patch.looped : existing.looped,
      updatedAt: Date.now(),
    };
    state.assignments = state.assignments.map((a) => (a.displayKey === displayKey ? next : a));
    if (patch.fpsCap !== undefined) state.settings = { ...state.settings, fpsCap: patch.fpsCap };
    emit('display-changed', { displayKey });
    return next;
  },

  async savePlaylist(input: PlaylistInput) {
    await delay(120);
    if (!input.name.trim() || input.items.length === 0) {
      throw { code: 'INVALID_PLAYLIST', message: 'Give the playlist a name and at least one wallpaper.', detail: null, retryable: false };
    }
    const existing = input.id ? state.playlists.find((p) => p.id === input.id) : undefined;
    const playlist: Playlist = {
      id: existing?.id ?? randomId('pl'),
      name: input.name.trim(),
      intervalSec: input.intervalSec,
      shuffle: input.shuffle,
      createdAt: existing?.createdAt ?? Date.now(),
      items: input.items.map((wallpaperId, position) => ({ wallpaperId, position })),
    };
    state.playlists = existing ? state.playlists.map((p) => (p.id === existing.id ? playlist : p)) : [...state.playlists, playlist];
    emit('playlist-changed', { id: playlist.id });
    return playlist;
  },

  async deletePlaylist(id: string) {
    await delay(100);
    state.playlists = state.playlists.filter((p) => p.id !== id);
    state.assignments = state.assignments.map((a) => (a.playlistId === id ? { ...a, playlistId: null, updatedAt: Date.now() } : a));
    emit('playlist-changed', { id });
  },

  async updateSettings(patch: Partial<Settings>) {
    state.settings = { ...state.settings, ...patch };
    emit('settings-changed', {});
    return state.settings;
  },

  async setPaused(paused: boolean) {
    state.sessionPaused = paused;
    state.host.paused = paused;
    state.host.pauseReason = paused ? 'user' : null;
    state.host.surfaces = state.host.surfaces.map((s) =>
      s.state === 'idle' || s.state === 'error' ? s : { ...s, state: paused ? 'paused' : 'playing', reason: paused ? 'user' : null },
    );
    emit('state-changed', { paused, reason: state.host.pauseReason });
    return state.host;
  },

  async exportPack(id: string, dest: string) {
    await delay(200);
    const wallpaper = state.wallpapers.find((w) => w.id === id);
    if (!wallpaper) throw { code: 'NOT_FOUND', message: 'Wallpaper not found.', detail: null, retryable: false };
    return dest;
  },

  async detectDisplays() {
    await delay(250);
    return state.displays;
  },

  async locateWallpaper(id: string) {
    const target = state.wallpapers.find((w) => w.id === id);
    if (!target) throw { code: 'NOT_FOUND', message: 'Wallpaper not found.', detail: null, retryable: false };
    const next = { ...target, missing: false, updatedAt: Date.now() };
    state.wallpapers = state.wallpapers.map((w) => (w.id === id ? next : w));
    emit('library-changed', { id });
    return next;
  },

  async openLogs() {
    await delay(30);
  },

  async onEvent(callback) {
    state.listeners.add(callback);
    return () => {
      state.listeners.delete(callback);
    };
  },
};
