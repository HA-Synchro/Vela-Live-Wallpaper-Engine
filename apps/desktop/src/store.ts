// UI store. Holds view state and the latest read models from Core.
// Core owns the truth; every action re-reads or merges the payload Core returns.

import { create } from 'zustand';

import { api } from './lib/api';
import type {
  ApplyResult,
  Assignment,
  DisplayInfo,
  DisplayOptionsPatch,
  HostError,
  HostState,
  Playlist,
  PlaylistInput,
  Route,
  Settings,
  Wallpaper,
} from './lib/types';
import { DEFAULT_SETTINGS } from './lib/types';
import { toApiError, type ApiError } from './lib/errors';
import { applyFilterPatch, INITIAL_FILTER, type LibraryFilterState } from './lib/libraryFilter';
import { validatePlaylistInput } from './lib/validation';
import { findSample } from './lib/samples';

export type ToastKind = 'success' | 'error' | 'info';

export interface Toast {
  id: string;
  kind: ToastKind;
  text: string;
}

export type DialogState =
  | { kind: 'confirm-remove'; id: string }
  | { kind: 'confirm-delete-playlist'; id: string }
  | { kind: 'consent'; packId: string }
  | { kind: 'display-picker'; wallpaperId: string }
  | { kind: 'error'; title: string; message: string; detail: string | null; retry: 'apply' | null }
  | null;

export type ApplyPhase = 'idle' | 'applying';

interface VelaStore {
  ready: boolean;
  bootError: string | null;
  route: Route;
  wallpapers: Wallpaper[];
  displays: DisplayInfo[];
  playlists: Playlist[];
  assignments: Assignment[];
  settings: Settings;
  host: HostState;
  appVersion: string;
  sessionPaused: boolean;

  filter: LibraryFilterState;
  selectedId: string | null;
  lastDisplayKey: string | null;
  applying: ApplyPhase;
  inspectorError: ApiError | null;
  lastAction: string | null;
  importing: boolean;
  toasts: Toast[];
  dialog: DialogState;
  playlistDraftId: string | null;

  init(): Promise<void>;
  refresh(): Promise<void>;
  setRoute(route: Route): void;
  setFilter(patch: Partial<LibraryFilterState>): void;
  select(id: string | null): void;
  setPlaylistDraft(id: string | null): void;
  pushToast(kind: ToastKind, text: string): void;
  dismissToast(id: string): void;
  closeDialog(): void;
  importByPicker(): Promise<void>;
  importFiles(paths: string[]): Promise<void>;
  toggleFavorite(id: string): Promise<void>;
  setProperty(id: string, key: string, value: unknown): Promise<void>;
  applySelected(): Promise<void>;
  applyWallpaperTo(id: string, displayKey: string): Promise<void>;
  retryApply(): Promise<void>;
  requestRemove(id: string): void;
  confirmRemove(id: string): Promise<void>;
  locateWallpaper(id: string): Promise<void>;
  exportPack(id: string): Promise<void>;
  applyPlaylist(displayKey: string, playlistId: string): Promise<void>;
  nextWallpaper(displayKey: string): Promise<void>;
  clearDisplay(displayKey: string): Promise<void>;
  setDisplayOptions(displayKey: string, patch: DisplayOptionsPatch): Promise<void>;
  savePlaylist(input: PlaylistInput): Promise<Playlist>;
  requestDeletePlaylist(id: string): void;
  deletePlaylist(id: string): Promise<void>;
  updateSettings(patch: Partial<Settings>): Promise<void>;
  restoreDefaults(): Promise<void>;
  setPaused(paused: boolean): Promise<void>;
  detectDisplays(): Promise<void>;
  chooseDisplayFor(wallpaperId: string, displayKey: string): Promise<void>;
  consentAndApply(packId: string): Promise<void>;
  finishOnboarding(): Promise<void>;
  openLogs(): Promise<void>;
}

let toastSeq = 0;
function newToastId(): string {
  toastSeq += 1;
  return `toast-${toastSeq}`;
}

let refreshTimer: number | null = null;

function mergeWallpaper(list: Wallpaper[], updated: Wallpaper): Wallpaper[] {
  return list.map((w) => (w.id === updated.id ? updated : w));
}

export const useVela = create<VelaStore>((set, get) => {
  /** Read the whole model from Core and keep local view state. */
  async function refresh(): Promise<void> {
    try {
      const boot = await api.bootstrap();
      const state = get();
      set({
        wallpapers: boot.wallpapers,
        displays: boot.displays,
        playlists: boot.playlists,
        assignments: boot.assignments,
        settings: boot.settings,
        host: boot.host,
        appVersion: boot.appVersion,
        sessionPaused: boot.paused,
        selectedId:
          state.selectedId && boot.wallpapers.some((w) => w.id === state.selectedId)
            ? state.selectedId
            : (state.selectedId === null ? null : (boot.wallpapers[0]?.id ?? null)),
        lastDisplayKey:
          state.lastDisplayKey && boot.displays.some((d) => d.key === state.lastDisplayKey)
            ? state.lastDisplayKey
            : (boot.assignments.find((a) => a.wallpaperId || a.playlistId)?.displayKey ??
              boot.displays.find((d) => d.primary)?.key ??
              null),
      });
    } catch (error) {
      const apiError = toApiError(error);
      set({ bootError: apiError.message });
    }
  }

  function scheduleRefresh(): void {
    if (refreshTimer !== null) return;
    refreshTimer = window.setTimeout(() => {
      refreshTimer = null;
      void refresh();
    }, 40);
  }

  async function applyInner(id: string, displayKey: string): Promise<void> {
    const wallpaper = get().wallpapers.find((w) => w.id === id);
    if (!wallpaper) return;
    set({ applying: 'applying', inspectorError: null });
    try {
      const result: ApplyResult = await api.applyWallpaper(displayKey, id);
      const display = get().displays.find((d) => d.key === displayKey);
      const assignments = [
        ...get().assignments.filter((a) => a.displayKey !== displayKey),
        result.assignment,
      ];
      set({
        applying: 'idle',
        lastDisplayKey: displayKey,
        assignments,
        lastAction: `Last applied to ${display?.name ?? 'the display'} just now.`,
      });
      get().pushToast('success', `${wallpaper.title} is now playing on ${display?.name ?? 'the display'}.`);
      scheduleRefresh();
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.code === 'NEEDS_CONSENT') {
        set({ applying: 'idle' });
        set({ dialog: { kind: 'consent', packId: id } });
        return;
      }
      set({ applying: 'idle', inspectorError: apiError });
    }
  }

  return {
    ready: false,
    bootError: null,
    route: 'library',
    wallpapers: [],
    displays: [],
    playlists: [],
    assignments: [],
    settings: DEFAULT_SETTINGS,
    host: { connected: false, paused: false, pauseReason: null, surfaces: [] },
    appVersion: '1.0.0',
    sessionPaused: false,
    filter: INITIAL_FILTER,
    selectedId: null,
    lastDisplayKey: null,
    applying: 'idle',
    inspectorError: null,
    lastAction: null,
    importing: false,
    toasts: [],
    dialog: null,
    playlistDraftId: null,

    async init() {
      set({ bootError: null });
      const boot = await api.bootstrap().catch((error) => {
        set({ bootError: toApiError(error).message, ready: true });
        return null;
      });
      if (!boot) return;
      set({
        ready: true,
        wallpapers: boot.wallpapers,
        displays: boot.displays,
        playlists: boot.playlists,
        assignments: boot.assignments,
        settings: boot.settings,
        host: boot.host,
        appVersion: boot.appVersion,
        sessionPaused: boot.paused,
        selectedId:
          boot.assignments.find((a) => a.wallpaperId)?.wallpaperId ?? boot.wallpapers[0]?.id ?? null,
        lastDisplayKey:
          boot.assignments.find((a) => a.wallpaperId || a.playlistId)?.displayKey ??
          boot.displays.find((d) => d.primary)?.key ??
          null,
      });
      await api.onEvent((event) => {
        if (event.name === 'toast') {
          const text = typeof event.payload.text === 'string' ? event.payload.text : '';
          const kind = event.payload.kind === 'error' ? 'error' : 'success';
          if (text) get().pushToast(kind, text);
          return;
        }
        scheduleRefresh();
      });
    },

    refresh,

    setRoute(route) {
      set({ route });
    },

    setFilter(patch) {
      set({ filter: applyFilterPatch(get().filter, patch) });
    },

    select(id) {
      set({ selectedId: id, inspectorError: null });
    },

    setPlaylistDraft(id) {
      set({ playlistDraftId: id });
    },

    pushToast(kind, text) {
      const toast: Toast = { id: newToastId(), kind, text };
      set({ toasts: [...get().toasts, toast].slice(-4) });
      window.setTimeout(() => get().dismissToast(toast.id), 4500);
    },

    dismissToast(id) {
      set({ toasts: get().toasts.filter((t) => t.id !== id) });
    },

    closeDialog() {
      set({ dialog: null });
    },

    async importByPicker() {
      try {
        const paths = await api.pickImportPaths();
        if (paths.length > 0) await get().importFiles(paths);
      } catch (error) {
        const apiError = toApiError(error);
        get().pushToast('error', apiError.message);
      }
    },

    async importFiles(paths) {
      if (paths.length === 0) return;
      set({ importing: true });
      try {
        const result = await api.importPaths(paths);
        const fresh = result.imported.filter((i) => !i.duplicate);
        const duplicates = result.imported.filter((i) => i.duplicate);
        if (fresh.length > 0) {
          get().pushToast(
            'success',
            fresh.length === 1 ? `Imported ${fresh[0].wallpaper.title}.` : `Imported ${fresh.length} wallpapers.`,
          );
          set({ selectedId: fresh[0].wallpaper.id });
        }
        if (duplicates.length > 0) {
          get().pushToast('info', duplicates.length === 1 ? `${duplicates[0].wallpaper.title} is already in your library.` : `${duplicates.length} files were already in your library.`);
        }
        for (const error of result.errors) {
          get().pushToast('error', `${error.path.split(/[\\/]/).pop() ?? error.path}: ${error.message}`);
        }
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      } finally {
        set({ importing: false });
      }
    },

    async toggleFavorite(id) {
      const target = get().wallpapers.find((w) => w.id === id);
      if (!target) return;
      const optimistic: Wallpaper = { ...target, favorite: !target.favorite };
      set({ wallpapers: mergeWallpaper(get().wallpapers, optimistic) });
      try {
        const updated = await api.updateWallpaper(id, { favorite: optimistic.favorite });
        set({ wallpapers: mergeWallpaper(get().wallpapers, updated) });
      } catch (error) {
        set({ wallpapers: mergeWallpaper(get().wallpapers, target) });
        get().pushToast('error', toApiError(error).message);
      }
    },

    async setProperty(id, key, value) {
      const target = get().wallpapers.find((w) => w.id === id);
      if (!target) return;
      const optimistic: Wallpaper = { ...target, values: { ...target.values, [key]: value } };
      set({ wallpapers: mergeWallpaper(get().wallpapers, optimistic) });
      try {
        const updated = await api.setProperty(id, key, value);
        set({ wallpapers: mergeWallpaper(get().wallpapers, updated) });
      } catch (error) {
        set({ wallpapers: mergeWallpaper(get().wallpapers, target) });
        get().pushToast('error', toApiError(error).message);
      }
    },

    async applySelected() {
      const { selectedId, displays, lastDisplayKey } = get();
      if (!selectedId) return;
      if (displays.length === 0) {
        get().pushToast('error', 'No display was found. Click Detect again in Displays.');
        return;
      }
      if (lastDisplayKey && displays.some((d) => d.key === lastDisplayKey)) {
        await applyInner(selectedId, lastDisplayKey);
        return;
      }
      if (displays.length === 1) {
        await applyInner(selectedId, displays[0].key);
        return;
      }
      set({ dialog: { kind: 'display-picker', wallpaperId: selectedId } });
    },

    async applyWallpaperTo(id, displayKey) {
      await applyInner(id, displayKey);
    },

    async retryApply() {
      const { selectedId, lastDisplayKey } = get();
      if (!selectedId || !lastDisplayKey) return;
      await applyInner(selectedId, lastDisplayKey);
    },

    requestRemove(id) {
      set({ dialog: { kind: 'confirm-remove', id } });
    },

    async confirmRemove(id) {
      set({ dialog: null });
      try {
        await api.removeWallpaper(id, true);
        const remaining = get().wallpapers.filter((w) => w.id !== id);
        set({
          wallpapers: remaining,
          selectedId: get().selectedId === id ? (remaining[0]?.id ?? null) : get().selectedId,
        });
        get().pushToast('success', 'Wallpaper removed.');
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async locateWallpaper(id) {
      try {
        const updated = await api.locateWallpaper(id);
        if (updated) {
          set({ wallpapers: mergeWallpaper(get().wallpapers, updated) });
          get().pushToast('success', `${updated.title} is linked again.`);
        }
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async exportPack(id) {
      const target = get().wallpapers.find((w) => w.id === id);
      if (!target) return;
      try {
        const written = await api.exportPack(id, `${target.id}.vela`);
        if (written) get().pushToast('success', `Exported ${target.title} to ${written.split(/[\\/]/).pop()}.`);
      } catch (error) {
        const apiError = toApiError(error);
        get().pushToast('error', apiError.detail ? `${apiError.message} ${apiError.detail}` : apiError.message);
      }
    },

    async applyPlaylist(displayKey, playlistId) {
      const playlist = get().playlists.find((p) => p.id === playlistId);
      if (!playlist) return;
      if (playlist.items.length === 0) {
        get().pushToast('error', 'Add at least one wallpaper to this playlist first.');
        return;
      }
      try {
        const result = await api.applyPlaylist(displayKey, playlistId);
        const display = get().displays.find((d) => d.key === displayKey);
        set({
          assignments: [...get().assignments.filter((a) => a.displayKey !== displayKey), result.assignment],
          lastDisplayKey: displayKey,
          lastAction: `${playlist.name} started on ${display?.name ?? 'the display'}.`,
        });
        get().pushToast('success', `${playlist.name} is now rotating on ${display?.name ?? 'the display'}.`);
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async nextWallpaper(displayKey) {
      try {
        await api.nextWallpaper(displayKey);
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async clearDisplay(displayKey) {
      try {
        await api.clearDisplay(displayKey);
        const assignments = get().assignments.map((a) =>
          a.displayKey === displayKey ? { ...a, wallpaperId: null, playlistId: null } : a,
        );
        set({ assignments });
        get().pushToast('success', 'Display cleared.');
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async setDisplayOptions(displayKey, patch) {
      const previous = get().assignments;
      const optimistic = previous.map((a) => (a.displayKey === displayKey ? { ...a, ...patch } : a));
      set({ assignments: optimistic });
      try {
        const updated = await api.updateDisplayOptions(displayKey, patch);
        set({
          assignments: get().assignments.map((a) => (a.displayKey === displayKey ? updated : a)),
        });
        if (patch.fpsCap !== undefined) {
          set({ settings: { ...get().settings, fpsCap: patch.fpsCap } });
        }
        set({ inspectorError: null });
      } catch (error) {
        set({ assignments: previous });
        const apiError = toApiError(error);
        set({ inspectorError: apiError });
      }
    },

    async savePlaylist(input) {
      const check = validatePlaylistInput(input);
      if (!check.ok) {
        throw new Error(check.errors[0]);
      }
      const saved = await api.savePlaylist(input);
      const exists = get().playlists.some((p) => p.id === saved.id);
      set({
        playlists: exists ? get().playlists.map((p) => (p.id === saved.id ? saved : p)) : [...get().playlists, saved],
        playlistDraftId: saved.id,
      });
      get().pushToast('success', `Saved ${saved.name}.`);
      return saved;
    },

    requestDeletePlaylist(id) {
      set({ dialog: { kind: 'confirm-delete-playlist', id } });
    },

    async deletePlaylist(id) {
      try {
        await api.deletePlaylist(id);
        set({
          playlists: get().playlists.filter((p) => p.id !== id),
          playlistDraftId: get().playlistDraftId === id ? null : get().playlistDraftId,
        });
        get().pushToast('success', 'Playlist deleted.');
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async updateSettings(patch) {
      const previous = get().settings;
      set({ settings: { ...previous, ...patch } });
      try {
        const saved = await api.updateSettings(patch);
        set({ settings: saved });
      } catch (error) {
        set({ settings: previous });
        get().pushToast('error', toApiError(error).message);
      }
    },

    async restoreDefaults() {
      const current = get().settings;
      const defaults: Partial<Settings> = {
        pauseFullscreen: DEFAULT_SETTINGS.pauseFullscreen,
        pauseOnBattery: DEFAULT_SETTINGS.pauseOnBattery,
        pauseLocked: DEFAULT_SETTINGS.pauseLocked,
        pauseRemote: DEFAULT_SETTINGS.pauseRemote,
        fpsCap: DEFAULT_SETTINGS.fpsCap,
      };
      await get().updateSettings(defaults);
      const kept = { ...current, ...defaults };
      if (kept.onboardingDone !== current.onboardingDone) {
        // nothing to restore for onboarding here
      }
      get().pushToast('success', 'Performance settings are back to defaults.');
    },

    async setPaused(paused) {
      const previous: HostState = get().host;
      set({
        sessionPaused: paused,
        host: { ...previous, paused, pauseReason: paused ? 'user' : null },
      });
      try {
        const host = await api.setPaused(paused);
        set({ host, sessionPaused: paused });
      } catch (error) {
        set({ host: previous, sessionPaused: previous.paused });
        get().pushToast('error', toApiError(error).message);
      }
    },

    async detectDisplays() {
      try {
        const displays = await api.detectDisplays();
        set({ displays });
        get().pushToast('info', `${displays.length} ${displays.length === 1 ? 'display' : 'displays'} detected.`);
        await get().refresh();
      } catch (error) {
        get().pushToast('error', toApiError(error).message);
      }
    },

    async chooseDisplayFor(wallpaperId, displayKey) {
      set({ dialog: null });
      await applyInner(wallpaperId, displayKey);
    },

    async consentAndApply(packId) {
      set({ dialog: null });
      const consented = get().settings.consentedPacks;
      if (!consented.includes(packId)) {
        await get().updateSettings({ consentedPacks: [...consented, packId] });
      }
      const displayKey = get().lastDisplayKey ?? get().displays.find((d) => d.primary)?.key ?? get().displays[0]?.key;
      if (displayKey) await applyInner(packId, displayKey);
    },

    async finishOnboarding() {
      set({ dialog: null });
      await get().updateSettings({ onboardingDone: true });
      const sample = findSample('aurora-drift');
      if (sample && get().displays.length > 0) {
        const displayKey = get().displays.find((d) => d.primary)?.key ?? get().displays[0].key;
        const already = get().wallpapers.some((w) => w.id === sample.id);
        if (already) {
          set({ selectedId: sample.id, route: 'library' });
          await applyInner(sample.id, displayKey);
        } else {
          set({ route: 'library' });
        }
      }
    },

    openLogs() {
      return api.openLogs().catch((error) => {
        get().pushToast('error', toApiError(error).message);
      });
    },
  };
});

/** Selector helper: an inline error or null. */
export function hostErrorOf(host: HostState): HostError | null {
  return host.lastError ?? host.surfaces.find((s) => s.error)?.error ?? null;
}
