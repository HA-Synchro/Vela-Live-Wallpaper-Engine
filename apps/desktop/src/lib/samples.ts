// Metadata for the 8 bundled CC0 sample packs.
// The packs themselves live in assets/samples/<id>/ and ship with the installer.
// The UI uses this list for Explore, the "Try a sample" cards and mock mode.

import type { PackProperty, WallpaperKind } from './types';

export type SampleCategory = 'All' | 'Web' | 'WebGL' | 'Minimal' | 'Nature' | 'Particles' | 'Clock';

export interface SampleMeta {
  id: string;
  title: string;
  kind: WallpaperKind;
  /** Short type badge, e.g. "WEB" or "WEBGL". */
  badge: string;
  category: Exclude<SampleCategory, 'All'>;
  blurb: string;
  /** Two colors used for the poster gradient in mock mode and previews. */
  accent: string;
  accent2: string;
  author: string;
  license: string;
  tags: string[];
  properties: PackProperty[];
  values: Record<string, unknown>;
  width: number;
  height: number;
  featured?: boolean;
}

export const SAMPLES: SampleMeta[] = [
  {
    id: 'aurora-drift',
    title: 'Aurora Drift',
    kind: 'web',
    badge: 'WEB',
    category: 'Web',
    blurb: 'Slow ribbons of light that fold like a northern sky.',
    accent: '#7C6CFF',
    accent2: '#55D6C2',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['aurora', 'gradient', 'night'],
    width: 3840,
    height: 2160,
    properties: [
      { key: 'speed', label: 'Flow speed', type: 'range', min: 0.25, max: 2, step: 0.05, default: 1, unit: '×' },
      { key: 'accent', label: 'Accent', type: 'color', default: '#7C6CFF' },
      { key: 'bloom', label: 'Glow', type: 'toggle', default: true },
    ],
    values: { speed: 1, accent: '#7C6CFF', bloom: true },
  },
  {
    id: 'neon-tide',
    title: 'Neon Tide',
    kind: 'web',
    badge: 'WEB',
    category: 'Web',
    blurb: 'Glowing surf that rolls across the dark.',
    accent: '#55D6C2',
    accent2: '#7C6CFF',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['neon', 'ocean', 'waves'],
    width: 3840,
    height: 2160,
    properties: [
      { key: 'speed', label: 'Tide speed', type: 'range', min: 0.2, max: 1.6, step: 0.05, default: 0.8, unit: '×' },
      {
        key: 'palette',
        label: 'Palette',
        type: 'select',
        default: 'violet-cyan',
        options: [
          { value: 'violet-cyan', label: 'Violet and cyan' },
          { value: 'sunset', label: 'Sunset' },
          { value: 'emerald', label: 'Emerald' },
        ],
      },
      { key: 'foam', label: 'Foam line', type: 'toggle', default: true },
    ],
    values: { speed: 0.8, palette: 'violet-cyan', foam: true },
  },
  {
    id: 'slow-orbit',
    title: 'Slow Orbit',
    kind: 'web',
    badge: 'WEBGL',
    category: 'WebGL',
    blurb: 'Rings of light turning around a quiet star.',
    accent: '#7C6CFF',
    accent2: '#F2B84B',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['orbit', 'rings', 'space'],
    width: 3840,
    height: 2160,
    featured: true,
    properties: [
      { key: 'speed', label: 'Orbit speed', type: 'range', min: 0.1, max: 1.5, step: 0.05, default: 0.5, unit: '×' },
      { key: 'glow', label: 'Glow color', type: 'color', default: '#7C6CFF' },
      { key: 'trails', label: 'Light trails', type: 'toggle', default: true },
    ],
    values: { speed: 0.5, glow: '#7C6CFF', trails: true },
  },
  {
    id: 'deep-forest',
    title: 'Deep Forest',
    kind: 'web',
    badge: 'WEB',
    category: 'Nature',
    blurb: 'Layered pines in drifting mist.',
    accent: '#2E7D5B',
    accent2: '#55D6C2',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['forest', 'mist', 'calm'],
    width: 2560,
    height: 1440,
    properties: [
      { key: 'mist', label: 'Mist drift', type: 'range', min: 0.2, max: 1.5, step: 0.05, default: 0.7, unit: '×' },
      {
        key: 'depth',
        label: 'Depth',
        type: 'select',
        default: 'mid',
        options: [
          { value: 'far', label: 'Far' },
          { value: 'mid', label: 'Mid' },
          { value: 'near', label: 'Near' },
        ],
      },
      { key: 'fireflies', label: 'Fireflies', type: 'toggle', default: true },
    ],
    values: { mist: 0.7, depth: 'mid', fireflies: true },
  },
  {
    id: 'rain-on-glass',
    title: 'Rain on Glass',
    kind: 'web',
    badge: 'WEB',
    category: 'Minimal',
    blurb: 'Rain beads and runs down a dark window.',
    accent: '#7FA7D9',
    accent2: '#55D6C2',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['rain', 'night', 'quiet'],
    width: 1920,
    height: 1080,
    properties: [
      { key: 'intensity', label: 'Rain intensity', type: 'range', min: 0.2, max: 2, step: 0.05, default: 1, unit: '×' },
      { key: 'tint', label: 'Tint', type: 'color', default: '#9DB8E8' },
      { key: 'streaks', label: 'Streaks', type: 'toggle', default: true },
    ],
    values: { intensity: 1, tint: '#9DB8E8', streaks: true },
  },
  {
    id: 'paper-kites',
    title: 'Paper Kites',
    kind: 'web',
    badge: 'WEB',
    category: 'Minimal',
    blurb: 'Paper kites that sway on a warm breeze.',
    accent: '#F2B84B',
    accent2: '#FF8A65',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['kites', 'warm', 'sky'],
    width: 2560,
    height: 1440,
    properties: [
      { key: 'wind', label: 'Wind speed', type: 'range', min: 0.2, max: 1.6, step: 0.05, default: 0.8, unit: '×' },
      {
        key: 'kites',
        label: 'Kites',
        type: 'select',
        default: '5',
        options: [
          { value: '3', label: '3 kites' },
          { value: '5', label: '5 kites' },
          { value: '7', label: '7 kites' },
        ],
      },
      { key: 'accent', label: 'Paper color', type: 'color', default: '#FFB74D' },
    ],
    values: { wind: 0.8, kites: '5', accent: '#FFB74D' },
  },
  {
    id: 'midnight-clock',
    title: 'Midnight Clock',
    kind: 'web',
    badge: 'WEB',
    category: 'Clock',
    blurb: 'A calm clock with tabular numerals.',
    accent: '#F6F2EA',
    accent2: '#7C6CFF',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['clock', 'minimal', 'time'],
    width: 1920,
    height: 1080,
    properties: [
      { key: 'seconds', label: 'Show seconds', type: 'toggle', default: true },
      { key: 'accent', label: 'Accent', type: 'color', default: '#F6F2EA' },
      {
        key: 'format',
        label: 'Hour format',
        type: 'select',
        default: '24',
        options: [
          { value: '24', label: '24 hour' },
          { value: '12', label: '12 hour' },
        ],
      },
    ],
    values: { seconds: true, accent: '#F6F2EA', format: '24' },
  },
  {
    id: 'star-dust',
    title: 'Star Dust',
    kind: 'web',
    badge: 'WEB',
    category: 'Particles',
    blurb: 'A slow field of drifting star particles.',
    accent: '#9BB8FF',
    accent2: '#55D6C2',
    author: 'Vela Studio',
    license: 'CC0-1.0',
    tags: ['stars', 'particles', 'drift'],
    width: 3840,
    height: 2160,
    properties: [
      { key: 'drift', label: 'Drift speed', type: 'range', min: 0.1, max: 1.5, step: 0.05, default: 0.5, unit: '×' },
      { key: 'count', label: 'Stars', type: 'range', min: 50, max: 300, step: 10, default: 140 },
      { key: 'tint', label: 'Tint', type: 'color', default: '#CFE0FF' },
    ],
    values: { drift: 0.5, count: 140, tint: '#CFE0FF' },
  },
];

export const SAMPLE_IDS = SAMPLES.map((s) => s.id);

export function findSample(id: string): SampleMeta | undefined {
  return SAMPLES.find((s) => s.id === id);
}

export function isSampleId(id: string): boolean {
  return SAMPLES.some((s) => s.id === id);
}

/** CSS background used as a poster when a live preview is not available (mock mode). */
export function samplePoster(sample: Pick<SampleMeta, 'accent' | 'accent2'>): string {
  return `radial-gradient(120% 90% at 18% 12%, ${sample.accent}66 0%, transparent 55%), radial-gradient(110% 90% at 86% 80%, ${sample.accent2}55 0%, transparent 60%), linear-gradient(160deg, #0B0D12 0%, #141822 55%, #1C2230 100%)`;
}
