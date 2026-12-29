// Plain-word status text for surfaces, shared by the hero, cards and trays.

import type { SurfaceState, SurfaceStatus } from './types';

export function reasonText(reason?: string | null): string {
  switch (reason) {
    case 'user':
      return 'Paused by you';
    case 'fullscreen':
      return 'Paused for fullscreen app';
    case 'battery':
      return 'Paused on battery';
    case 'lock':
      return 'Paused while the PC is locked';
    case 'remote':
      return 'Paused on remote desktop';
    default:
      return 'Paused';
  }
}

export function surfaceStateText(surface: SurfaceStatus | null | undefined, sessionPaused: boolean): string {
  if (!surface) return sessionPaused ? 'Paused by you' : 'Nothing is playing';
  switch (surface.state) {
    case 'playing':
      return 'Playing';
    case 'paused':
      return reasonText(surface.reason);
    case 'starting':
      return 'Starting';
    case 'error':
      return surface.error ? surface.error.message : 'Error';
    case 'idle':
    default:
      return 'Idle';
  }
}

export function stateTone(state: SurfaceState): 'live' | 'paused' | 'error' | 'idle' {
  switch (state) {
    case 'playing':
      return 'live';
    case 'paused':
    case 'starting':
      return 'paused';
    case 'error':
      return 'error';
    default:
      return 'idle';
  }
}
