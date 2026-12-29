import { getCurrentWebview } from '@tauri-apps/api/webview';
import { useEffect, useState } from 'react';

import { Dialogs } from './components/Dialogs';
import { Onboarding } from './components/Onboarding';
import { Sidebar } from './components/Sidebar';
import { Toasts } from './components/Toasts';
import { isMockMode } from './lib/api';
import { DisplaysScreen } from './screens/DisplaysScreen';
import { ExploreScreen } from './screens/ExploreScreen';
import { LibraryScreen } from './screens/LibraryScreen';
import { PlaylistsScreen } from './screens/PlaylistsScreen';
import { SettingsScreen } from './screens/SettingsScreen';
import { useVela } from './store';

export default function App() {
  const ready = useVela((s) => s.ready);
  const bootError = useVela((s) => s.bootError);
  const route = useVela((s) => s.route);
  const settings = useVela((s) => s.settings);
  const onboardingDone = settings.onboardingDone;
  const init = useVela((s) => s.init);
  const [dropActive, setDropActive] = useState(false);

  useEffect(() => {
    void init();
  }, [init]);

  // Global keyboard shortcuts: Ctrl+O import, Ctrl+F search, Ctrl+, settings.
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const mod = event.ctrlKey || event.metaKey;
      if (!mod || event.altKey) return;
      const key = event.key.toLowerCase();
      const store = useVela.getState();
      if (key === 'o') {
        event.preventDefault();
        void store.importByPicker();
      } else if (key === 'f') {
        event.preventDefault();
        if (store.route !== 'library') store.setRoute('library');
        window.setTimeout(() => window.dispatchEvent(new Event('vela-focus-search')), 0);
      } else if (key === ',') {
        event.preventDefault();
        store.setRoute('settings');
      }
    }
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // Drag and drop from Explorer into the window imports the dropped files.
  useEffect(() => {
    if (isMockMode) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === 'enter' || payload.type === 'over') {
          setDropActive(true);
        } else if (payload.type === 'leave') {
          setDropActive(false);
        } else if (payload.type === 'drop') {
          setDropActive(false);
          if (payload.paths.length > 0) {
            const store = useVela.getState();
            store.setRoute('library');
            void store.importFiles(payload.paths);
          }
        }
      })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {
        // Drag and drop is a shortcut; the Import button always works.
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  if (!ready && !bootError) {
    return (
      <div className="splash" role="status">
        <span className="brand-mark" aria-hidden="true">
          V
        </span>
        <span>Starting Vela…</span>
      </div>
    );
  }

  if (bootError) {
    return (
      <div className="splash" role="alert">
        <strong style={{ color: 'var(--paper)', fontSize: 18 }}>Vela could not start</strong>
        <span>{bootError}</span>
        <div style={{ display: 'flex', gap: 8 }}>
          <button type="button" className="btn primary" onClick={() => void init()}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  if (!onboardingDone) {
    return (
      <>
        <Onboarding />
        <Toasts />
      </>
    );
  }

  return (
    <div className="app">
      <Sidebar />
      {route === 'library' ? <LibraryScreen /> : null}
      {route === 'explore' ? <ExploreScreen /> : null}
      {route === 'displays' ? <DisplaysScreen /> : null}
      {route === 'playlists' ? <PlaylistsScreen /> : null}
      {route === 'settings' ? <SettingsScreen /> : null}
      <Dialogs />
      <Toasts />
      {dropActive ? (
        <div className="drop-overlay" aria-hidden="true">
          <span>Drop files to import</span>
        </div>
      ) : null}
    </div>
  );
}
