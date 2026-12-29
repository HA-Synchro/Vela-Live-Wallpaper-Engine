import { Star } from 'lucide-react';
import { useState } from 'react';

import { findSample } from '../lib/samples';
import { describeFacts } from '../lib/format';
import type { Wallpaper } from '../lib/types';
import { WallpaperPreview } from './Preview';

export function coverBadge(wallpaper: Wallpaper, compact = false): string {
  if (wallpaper.kind === 'web') {
    return findSample(wallpaper.id)?.badge ?? (compact ? 'WEB' : 'WEB');
  }
  if (wallpaper.kind === 'video') {
    if (!compact && wallpaper.height && wallpaper.height >= 2160) return 'VIDEO · 4K';
    if (!compact && wallpaper.height && wallpaper.height >= 1080) return 'VIDEO · 1080P';
    return 'VIDEO';
  }
  return wallpaper.kind === 'gif' ? 'GIF' : 'IMAGE';
}

export function cardFacts(wallpaper: Wallpaper): string {
  if (wallpaper.kind === 'web') {
    const count = wallpaper.properties.length;
    return count > 0 ? `${count} ${count === 1 ? 'property' : 'properties'}` : 'Interactive web';
  }
  return describeFacts({
    kind: wallpaper.kind,
    width: wallpaper.width,
    height: wallpaper.height,
    durationMs: wallpaper.durationMs,
  });
}

interface WallpaperCardProps {
  wallpaper: Wallpaper;
  selected: boolean;
  liveOn: boolean;
  onSelect: () => void;
  onApply: () => void;
  onToggleFavorite: () => void;
  onLocate: () => void;
  onRemove: () => void;
}

export function WallpaperCard({
  wallpaper,
  selected,
  liveOn,
  onSelect,
  onApply,
  onToggleFavorite,
  onLocate,
  onRemove,
}: WallpaperCardProps) {
  const [hover, setHover] = useState(false);

  return (
    <div
      className={`card${selected ? ' selected' : ''}${liveOn ? ' live-on' : ''}`}
      role="button"
      tabIndex={0}
      aria-pressed={selected}
      aria-label={`${wallpaper.title}, ${coverBadge(wallpaper)}. ${cardFacts(wallpaper)}${liveOn ? '. Live on a display' : ''}${wallpaper.missing ? '. Missing file' : ''}`}
      onClick={onSelect}
      onDoubleClick={onApply}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          onSelect();
        }
        if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
          event.preventDefault();
          onApply();
        }
      }}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
    >
      <div className="card-cover">
        <WallpaperPreview
          wallpaper={wallpaper}
          live={hover && wallpaper.kind === 'video'}
          variant="card"
        />
        <div className="cover-badges">
          <span className="badge">{coverBadge(wallpaper)}</span>
        </div>
        <button
          type="button"
          className={`cover-fav${wallpaper.favorite ? ' on' : ''}`}
          aria-label={wallpaper.favorite ? `Remove ${wallpaper.title} from favorites` : `Add ${wallpaper.title} to favorites`}
          aria-pressed={wallpaper.favorite}
          onClick={(event) => {
            event.stopPropagation();
            onToggleFavorite();
          }}
        >
          <Star size={15} fill={wallpaper.favorite ? 'currentColor' : 'none'} aria-hidden="true" />
        </button>
        {liveOn ? (
          <span className="pill cover-live">
            <span className="dot" style={{ width: 6, height: 6 }} aria-hidden="true" />
            Live
          </span>
        ) : null}
        {wallpaper.missing ? (
          <div className="cover-missing">
            <strong style={{ color: 'var(--warn)' }}>Missing file</strong>
            <div style={{ display: 'flex', gap: 6 }}>
              <button
                type="button"
                className="btn small"
                onClick={(event) => {
                  event.stopPropagation();
                  onLocate();
                }}
              >
                Locate
              </button>
              <button
                type="button"
                className="btn small danger"
                onClick={(event) => {
                  event.stopPropagation();
                  onRemove();
                }}
              >
                Remove
              </button>
            </div>
          </div>
        ) : null}
      </div>
      <div className="card-body">
        <span className="card-title">{wallpaper.title}</span>
        <span className="card-facts">{cardFacts(wallpaper)}</span>
      </div>
    </div>
  );
}
