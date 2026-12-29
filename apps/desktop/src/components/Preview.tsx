import { useState, type CSSProperties } from 'react';

import { wallpaperAssetUrl, isMockMode } from '../lib/api';
import { findSample } from '../lib/samples';
import type { Wallpaper } from '../lib/types';

const FALLBACK_PAIRS: [string, string][] = [
  ['#7C6CFF', '#55D6C2'],
  ['#F2B84B', '#FF8A65'],
  ['#3E9B74', '#9BE7C4'],
  ['#7FA7D9', '#C9D7F2'],
  ['#D96C9B', '#7C6CFF'],
  ['#55D6C2', '#2A6F9E'],
];

export function paletteFor(id: string): { a: string; b: string } {
  const sample = findSample(id);
  if (sample) return { a: sample.accent, b: sample.accent2 };
  let hash = 0;
  for (let i = 0; i < id.length; i += 1) hash = (hash * 31 + id.charCodeAt(i)) >>> 0;
  const [a, b] = FALLBACK_PAIRS[hash % FALLBACK_PAIRS.length];
  return { a, b };
}

export function posterStyle(id: string): CSSProperties {
  const { a, b } = paletteFor(id);
  return {
    background: `radial-gradient(120% 95% at 16% 10%, ${a}66 0%, transparent 56%), radial-gradient(105% 90% at 88% 84%, ${b}55 0%, transparent 60%), linear-gradient(160deg, #0B0D12 0%, #141822 55%, #1C2230 100%)`,
  };
}

export function Poster({ id }: { id: string }) {
  return <div className="poster" style={posterStyle(id)} aria-hidden="true" />;
}

interface PreviewProps {
  wallpaper: Wallpaper;
  /** Play video / load the live web preview. Cards pass true on hover. */
  live?: boolean;
  variant: 'card' | 'inspector' | 'hero' | 'thumb';
}

/**
 * Shows the real media when running inside Tauri, and a themed poster
 * otherwise (browser mock mode, missing files, load errors).
 */
export function WallpaperPreview({ wallpaper, live = false, variant }: PreviewProps) {
  const [failed, setFailed] = useState(false);
  const showPoster = () => <Poster id={wallpaper.id} />;

  if (isMockMode || failed || wallpaper.missing) return showPoster();

  if (wallpaper.kind === 'web') {
    if (!live) return showPoster();
    const entry = wallpaper.entry ?? 'index.html';
    return (
      <iframe
        title={`${wallpaper.title} live preview`}
        src={wallpaperAssetUrl(wallpaper.id, entry)}
        sandbox="allow-scripts"
        loading="lazy"
        tabIndex={-1}
      />
    );
  }

  const file = wallpaper.entry;
  if (!file) return showPoster();

  if (wallpaper.kind === 'video') {
    return (
      <video
        src={wallpaperAssetUrl(wallpaper.id, file)}
        muted
        loop
        playsInline
        autoPlay={live}
        preload={variant === 'card' || variant === 'thumb' ? 'none' : 'metadata'}
        disablePictureInPicture
        onError={() => setFailed(true)}
        tabIndex={-1}
      />
    );
  }

  return (
    <img
      src={wallpaperAssetUrl(wallpaper.id, wallpaper.preview ?? file)}
      alt=""
      draggable={false}
      loading="lazy"
      onError={() => setFailed(true)}
    />
  );
}
