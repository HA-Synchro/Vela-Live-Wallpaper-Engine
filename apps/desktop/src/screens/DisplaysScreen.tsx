import { Maximize2, RefreshCw } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';

import { Poster } from '../components/Preview';
import { StatusPill, Toggle } from '../components/Controls';
import { formatScale } from '../lib/format';
import { surfaceStateText } from '../lib/status';
import { useVela } from '../store';

export function DisplaysScreen() {
  const displays = useVela((s) => s.displays);
  const assignments = useVela((s) => s.assignments);
  const wallpapers = useVela((s) => s.wallpapers);
  const playlists = useVela((s) => s.playlists);
  const host = useVela((s) => s.host);
  const settings = useVela((s) => s.settings);
  const sessionPaused = useVela((s) => s.sessionPaused);
  const detectDisplays = useVela((s) => s.detectDisplays);
  const setDisplayOptions = useVela((s) => s.setDisplayOptions);
  const clearDisplay = useVela((s) => s.clearDisplay);
  const nextWallpaper = useVela((s) => s.nextWallpaper);
  const updateSettings = useVela((s) => s.updateSettings);
  const setRoute = useVela((s) => s.setRoute);

  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (displays.length === 0) return;
    if (!selectedKey || !displays.some((d) => d.key === selectedKey)) {
      setSelectedKey((displays.find((d) => d.primary) ?? displays[0]).key);
    }
  }, [displays, selectedKey]);

  const selected = displays.find((d) => d.key === selectedKey) ?? displays[0] ?? null;
  const assignment = selected ? assignments.find((a) => a.displayKey === selected.key) : undefined;
  const surface = selected ? host.surfaces.find((s) => s.displayKey === selected.key) : undefined;
  const wallpaper = assignment?.wallpaperId ? wallpapers.find((w) => w.id === assignment.wallpaperId) : undefined;
  const playlist = assignment?.playlistId ? playlists.find((p) => p.id === assignment.playlistId) : undefined;

  // Fit every monitor into a fixed stage height, keeping aspect ratios.
  const layout = useMemo(() => {
    if (displays.length === 0) return [];
    const maxW = Math.max(...displays.map((d) => d.width));
    const maxH = Math.max(...displays.map((d) => d.height));
    const scale = Math.min(360 / maxW, 220 / maxH);
    return displays.map((d) => ({ ...d, cssW: Math.max(120, Math.round(d.width * scale)), cssH: Math.max(70, Math.round(d.height * scale)) }));
  }, [displays]);

  const playingTitle = wallpaper?.title ?? playlist?.name ?? surface?.title ?? null;

  return (
    <div className="workspace single">
      <main className="main" aria-label="Displays">
        <div className="screen-head">
          <div>
            <h1 className="page-title">Displays</h1>
            <p className="page-sub">
              {displays.length} {displays.length === 1 ? 'display' : 'displays'} detected · click a monitor to change
              what plays on it
            </p>
          </div>
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() => {
              setBusy(true);
              void detectDisplays().finally(() => setBusy(false));
            }}
          >
            <RefreshCw size={15} aria-hidden="true" />
            {busy ? 'Detecting…' : 'Detect again'}
          </button>
        </div>

        {displays.length === 0 ? (
          <div className="empty-drop">
            <h2>No display found</h2>
            <p>Vela could not read the monitor layout. Check the connection, then click Detect again.</p>
            <button type="button" className="btn primary" onClick={() => void detectDisplays()}>
              Detect again
            </button>
          </div>
        ) : (
          <div className="display-layout">
            <div className="display-stage" role="group" aria-label="Monitor layout">
              <div className="display-monitors">
                {layout.map((monitor) => {
                  const monitorAssignment = assignments.find((a) => a.displayKey === monitor.key);
                  const monitorSurface = host.surfaces.find((s) => s.displayKey === monitor.key);
                  const monitorWallpaper = monitorAssignment?.wallpaperId
                    ? wallpapers.find((w) => w.id === monitorAssignment.wallpaperId)
                    : undefined;
                  const monitorPlaying = monitorSurface?.state === 'playing' || monitorSurface?.state === 'paused' || monitorSurface?.state === 'starting' || Boolean(monitorSurface?.title);
                  return (
                    <button
                      key={monitor.key}
                      type="button"
                      className={`monitor${selected?.key === monitor.key ? ' selected' : ''}`}
                      aria-pressed={selected?.key === monitor.key}
                      aria-label={`${monitor.name}, ${monitor.width} by ${monitor.height}. ${monitorPlaying ? 'Live' : 'Empty'}`}
                      onClick={() => setSelectedKey(monitor.key)}
                    >
                      <div className="monitor-screen" style={{ width: monitor.cssW, height: monitor.cssH }}>
                        {monitorWallpaper ? (
                          <Poster id={monitorWallpaper.id} />
                        ) : monitorPlaying ? (
                          <Poster id={monitor.key} />
                        ) : (
                          <div
                            style={{
                              position: 'absolute',
                              inset: 0,
                              display: 'grid',
                              placeItems: 'center',
                              color: 'var(--faint)',
                              fontSize: 12,
                            }}
                          >
                            Empty
                          </div>
                        )}
                        {monitorPlaying ? (
                          <span className="pill cover-live">
                            <span
                              className={`dot${monitorSurface?.state === 'playing' ? '' : ' paused'}`}
                              style={{ width: 6, height: 6 }}
                              aria-hidden="true"
                            />
                            {monitorSurface?.state === 'playing' ? 'Live' : monitorSurface?.state === 'paused' ? 'Paused' : 'Starting'}
                          </span>
                        ) : null}
                      </div>
                      <div className="monitor-info">
                        <strong>
                          {monitor.name}
                          {monitor.primary ? ' · Primary' : ''}
                        </strong>
                        <span className="tnum">
                          {monitor.width} × {monitor.height} · {formatScale(monitor.scale)}
                        </span>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {selected ? (
              <div className="display-panel">
                <div className="field-row" style={{ alignItems: 'flex-start' }}>
                  <div>
                    <div className="section-label">Selected display</div>
                    <h2 className="section-title" style={{ fontSize: 20, lineHeight: 26, marginTop: 4 }}>
                      {selected.name}
                    </h2>
                    <div className="page-sub">
                      {selected.width} × {selected.height} · {selected.scale * 100}% scaling · {selected.dpi} DPI
                    </div>
                  </div>
                  {surface ? <StatusPill state={surface.state} label={surfaceStateText(surface, sessionPaused)} /> : <span className="pill muted">Off</span>}
                </div>

                <div>
                  <div className="kv">
                    <span>Playing</span>
                    <span style={{ textAlign: 'right' }}>
                      {playingTitle ? (
                        <>
                          <strong>{playingTitle}</strong>
                          {wallpaper ? ` · ${wallpaper.kind === 'web' ? 'Web' : wallpaper.kind === 'video' ? 'Video' : wallpaper.kind === 'gif' ? 'GIF' : 'Image'}` : null}
                          {playlist ? ` · ${playlist.name}` : null}
                        </>
                      ) : (
                        'Nothing yet'
                      )}
                    </span>
                  </div>
                  {surface?.error ? (
                    <div className="feedback error" role="alert" style={{ marginTop: 10 }}>
                      <div className="feedback-row">{surface.error.message}</div>
                      {surface.error.detail ? <div>{surface.error.detail}</div> : null}
                    </div>
                  ) : null}
                </div>

                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                  <button type="button" className="btn primary" onClick={() => setRoute('library')}>
                    <Maximize2 size={15} aria-hidden="true" />
                    Change wallpaper
                  </button>
                  {playlist ? (
                    <button type="button" className="btn" onClick={() => void nextWallpaper(selected.key)}>
                      Next wallpaper
                    </button>
                  ) : null}
                  {assignment?.wallpaperId || assignment?.playlistId ? (
                    <button type="button" className="btn ghost" onClick={() => void clearDisplay(selected.key)}>
                      Clear display
                    </button>
                  ) : null}
                </div>

                <div style={{ borderTop: '1px solid var(--line)', paddingTop: 8 }}>
                  <Toggle
                    label={`Play audio on ${selected.name}`}
                    hint="Only one display plays audio at a time."
                    checked={assignment?.audio ?? false}
                    onChange={(next) => {
                      if (assignment) void setDisplayOptions(selected.key, { audio: next });
                    }}
                  />
                  <Toggle
                    label="Pause both when a game is fullscreen"
                    hint="Applies to every display. Also in Settings."
                    checked={settings.pauseFullscreen}
                    onChange={(next) => void updateSettings({ pauseFullscreen: next })}
                  />
                </div>
              </div>
            ) : null}
          </div>
        )}
      </main>
    </div>
  );
}
