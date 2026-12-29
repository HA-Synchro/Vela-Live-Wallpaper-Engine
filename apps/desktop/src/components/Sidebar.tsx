import { Compass, ListMusic, Library, Monitor, Pause, Play, Settings } from 'lucide-react';

import { useVela } from '../store';
import type { Route } from '../lib/types';

const NAV: { route: Route; label: string; Icon: typeof Library }[] = [
  { route: 'library', label: 'Library', Icon: Library },
  { route: 'explore', label: 'Explore', Icon: Compass },
  { route: 'playlists', label: 'Playlists', Icon: ListMusic },
  { route: 'displays', label: 'Displays', Icon: Monitor },
  { route: 'settings', label: 'Settings', Icon: Settings },
];

export function Sidebar() {
  const route = useVela((s) => s.route);
  const setRoute = useVela((s) => s.setRoute);
  const host = useVela((s) => s.host);
  const settings = useVela((s) => s.settings);
  const sessionPaused = useVela((s) => s.sessionPaused);
  const setPaused = useVela((s) => s.setPaused);

  const liveCount = host.surfaces.filter((s) => s.state === 'playing' || s.state === 'paused' || s.state === 'starting').length;
  const autopause = settings.pauseFullscreen || settings.pauseOnBattery || settings.pauseLocked || settings.pauseRemote;

  return (
    <aside className="sidebar" aria-label="Main navigation">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true">
          V
        </span>
        Vela
      </div>
      <div className="nav-section">Studio</div>
      <nav className="nav-list" aria-label="Screens">
        {NAV.map(({ route: target, label, Icon }) => (
          <button
            key={target}
            type="button"
            className={`nav-item${route === target ? ' active' : ''}`}
            aria-current={route === target ? 'page' : undefined}
            onClick={() => setRoute(target)}
          >
            <Icon size={17} strokeWidth={2} aria-hidden="true" />
            {label}
          </button>
        ))}
      </nav>

      <div className="sidebar-foot">
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <span className={`dot${liveCount > 0 && !sessionPaused ? '' : ' idle'}`} aria-hidden="true" />
          <strong>
            {liveCount > 0 ? `${liveCount} ${liveCount === 1 ? 'display' : 'displays'} live` : 'No display live'}
          </strong>
        </div>
        <div>
          {settings.fpsCap} FPS cap · {autopause ? 'Autopause on' : 'Autopause off'}
        </div>
        {liveCount > 0 ? (
          <button
            type="button"
            className="btn ghost small"
            style={{ marginTop: 4, alignSelf: 'flex-start', paddingLeft: 0 }}
            onClick={() => void setPaused(!sessionPaused)}
          >
            {sessionPaused ? <Play size={13} aria-hidden="true" /> : <Pause size={13} aria-hidden="true" />}
            {sessionPaused ? 'Resume all' : 'Pause all'}
          </button>
        ) : null}
      </div>
    </aside>
  );
}
