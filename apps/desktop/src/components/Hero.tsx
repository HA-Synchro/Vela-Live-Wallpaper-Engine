import { Pause, Play } from 'lucide-react';

import { useVela } from '../store';
import { formatDuration } from '../lib/format';
import { surfaceStateText } from '../lib/status';
import { Poster, WallpaperPreview } from './Preview';

/** The "Active now" hero: always shows what is playing on the primary display. */
export function Hero() {
  const displays = useVela((s) => s.displays);
  const assignments = useVela((s) => s.assignments);
  const wallpapers = useVela((s) => s.wallpapers);
  const playlists = useVela((s) => s.playlists);
  const host = useVela((s) => s.host);
  const sessionPaused = useVela((s) => s.sessionPaused);
  const setPaused = useVela((s) => s.setPaused);
  const select = useVela((s) => s.select);
  const setRoute = useVela((s) => s.setRoute);

  const primary = displays.find((d) => d.primary) ?? displays[0];
  const assignment = primary ? assignments.find((a) => a.displayKey === primary.key) : undefined;
  const surface = primary ? host.surfaces.find((s) => s.displayKey === primary.key) : undefined;
  const wallpaper = assignment?.wallpaperId ? wallpapers.find((w) => w.id === assignment.wallpaperId) : undefined;
  const playlist = assignment?.playlistId ? playlists.find((p) => p.id === assignment.playlistId) : undefined;

  const hasContent = Boolean(wallpaper || playlist || surface?.title);
  const state = surface?.state ?? 'idle';
  const stateText = surfaceStateText(surface ?? null, sessionPaused);
  const title = wallpaper?.title ?? playlist?.name ?? surface?.title ?? 'Nothing playing yet';
  const dotClass = state === 'playing' ? '' : state === 'error' ? ' error' : state === 'idle' ? ' idle' : ' paused';

  let meta = 'Pick a wallpaper below and click Apply.';
  if (wallpaper) {
    const parts: string[] = [];
    parts.push(wallpaper.kind === 'web' ? 'Interactive web' : wallpaper.kind === 'video' ? 'Video' : wallpaper.kind === 'gif' ? 'GIF' : 'Image');
    if (wallpaper.width && wallpaper.height) parts.push(`${wallpaper.width} × ${wallpaper.height}`);
    if (wallpaper.durationMs) parts.push(formatDuration(wallpaper.durationMs));
    meta = parts.join(' · ');
    if (playlist) meta += ` · from playlist ${playlist.name}`;
  } else if (playlist) {
    meta = `Playlist · ${playlist.items.length} ${playlist.items.length === 1 ? 'item' : 'items'}`;
  }

  return (
    <section
      className={`hero${hasContent ? '' : ' empty'}`}
      aria-label="Active now"
      tabIndex={hasContent ? 0 : -1}
      role={hasContent ? 'button' : undefined}
      onClick={() => {
        if (wallpaper) {
          select(wallpaper.id);
        } else if (playlist) {
          setRoute('playlists');
        }
      }}
      onKeyDown={(event) => {
        if (!hasContent || event.target !== event.currentTarget) return;
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          if (wallpaper) select(wallpaper.id);
          else setRoute('playlists');
        }
      }}
    >
      <div>
        <div className={`section-label${state === 'playing' ? ' live' : ''}`}>
          <span className={`dot${dotClass}`} aria-hidden="true" />
          Active now{primary ? ` · ${primary.name}` : ''}
        </div>
        <h2 className="hero-title">{title}</h2>
        <div className="hero-meta">{meta}</div>
        <div className="hero-actions">
          {hasContent ? (
            <>
              <span className={`pill${state === 'playing' ? '' : state === 'error' ? ' error' : ' paused'}`}>
                {stateText}
              </span>
              <button
                type="button"
                className="btn secondary small"
                onClick={(event) => {
                  event.stopPropagation();
                  void setPaused(!sessionPaused);
                }}
              >
                {sessionPaused ? <Play size={13} aria-hidden="true" /> : <Pause size={13} aria-hidden="true" />}
                {sessionPaused ? 'Resume' : 'Pause'}
              </button>
            </>
          ) : (
            <button
              type="button"
              className="btn small"
              onClick={(event) => {
                event.stopPropagation();
                setRoute('displays');
              }}
            >
              Choose a display
            </button>
          )}
        </div>
      </div>
      <div className="hero-cover">
        {wallpaper ? (
          <WallpaperPreview wallpaper={wallpaper} live={false} variant="hero" />
        ) : (
          <Poster id={playlist?.items[0]?.wallpaperId ?? 'vela-hero'} />
        )}
      </div>
    </section>
  );
}
