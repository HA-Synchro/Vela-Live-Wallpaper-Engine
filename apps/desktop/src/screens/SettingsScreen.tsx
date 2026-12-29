import { useState } from 'react';

import { Segmented, Toggle } from '../components/Controls';
import { isMockMode } from '../lib/api';
import { FPS_CAPS } from '../lib/validation';
import { useVela } from '../store';

type Tab = 'performance' | 'general' | 'storage' | 'about';

const TABS: { id: Tab; label: string }[] = [
  { id: 'performance', label: 'Performance' },
  { id: 'general', label: 'General' },
  { id: 'storage', label: 'Storage' },
  { id: 'about', label: 'About' },
];

const LICENSES: [string, string][] = [
  ['Tauri 2', 'MIT OR Apache-2.0'],
  ['Rust standard library', 'MIT OR Apache-2.0'],
  ['React', 'MIT'],
  ['Vite', 'MIT'],
  ['Zustand', 'MIT'],
  ['Lucide icons', 'ISC'],
  ['SQLite (bundled)', 'Public domain'],
  ['rusqlite', 'MIT'],
  ['windows crate', 'MIT OR Apache-2.0'],
  ['wry (WebView2 wrapper)', 'MIT OR Apache-2.0'],
  ['zip, walkdir, sha2, hex, uuid crates', 'MIT OR Apache-2.0 / MIT / Unlicense'],
  ['Microsoft Edge WebView2 Runtime', 'Free runtime, ships with Windows'],
  ['Vela sample packs', 'CC0-1.0'],
];

export function SettingsScreen() {
  const [tab, setTab] = useState<Tab>('performance');
  const settings = useVela((s) => s.settings);
  const wallpapers = useVela((s) => s.wallpapers);
  const playlists = useVela((s) => s.playlists);
  const appVersion = useVela((s) => s.appVersion);
  const sessionPaused = useVela((s) => s.sessionPaused);
  const updateSettings = useVela((s) => s.updateSettings);
  const restoreDefaults = useVela((s) => s.restoreDefaults);
  const setPaused = useVela((s) => s.setPaused);
  const openLogs = useVela((s) => s.openLogs);
  const importByPicker = useVela((s) => s.importByPicker);

  return (
    <div className="workspace single">
      <main className="main" aria-label="Settings">
        <div className="screen-head">
          <div>
            <h1 className="page-title">Settings</h1>
            <p className="page-sub">Changes save instantly and apply to the running host.</p>
          </div>
        </div>

        <div className="settings-layout">
          <div className="tab-list" role="tablist" aria-label="Settings sections">
            {TABS.map((item) => (
              <button
                key={item.id}
                type="button"
                role="tab"
                id={`tab-${item.id}`}
                aria-selected={tab === item.id}
                aria-controls={`panel-${item.id}`}
                className={`tab${tab === item.id ? ' active' : ''}`}
                onClick={() => setTab(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>

          <div>
            {tab === 'performance' ? (
              <div role="tabpanel" id="panel-performance" aria-labelledby="tab-performance">
                <div className="panel">
                  <h3>Pause rules</h3>
                  <p className="hint">
                    Vela checks these every half second. A pause finishes in under one second.
                  </p>
                  <Toggle
                    label="Pause when a fullscreen app is in front"
                    hint="Games, videos and presentations that cover a whole display."
                    checked={settings.pauseFullscreen}
                    onChange={(next) => void updateSettings({ pauseFullscreen: next })}
                  />
                  <Toggle
                    label="Pause on battery power"
                    hint="Resumes when the PC is plugged in."
                    checked={settings.pauseOnBattery}
                    onChange={(next) => void updateSettings({ pauseOnBattery: next })}
                  />
                  <Toggle
                    label="Pause when the PC is locked"
                    hint="Also pauses when the display turns off."
                    checked={settings.pauseLocked}
                    onChange={(next) => void updateSettings({ pauseLocked: next })}
                  />
                  <Toggle
                    label="Pause on remote desktop"
                    hint="Stops rendering during a Remote Desktop session."
                    checked={settings.pauseRemote}
                    onChange={(next) => void updateSettings({ pauseRemote: next })}
                  />
                </div>
                <div className="panel">
                  <h3>Frame rate</h3>
                  <div className="setting-row">
                    <div>
                      <span className="field-label">Frame-rate cap</span>
                      <span className="hint">Lower caps use less battery and make less heat. Default: 30.</span>
                    </div>
                    <Segmented
                      label="Frame-rate cap"
                      value={settings.fpsCap}
                      options={FPS_CAPS.map((cap) => ({ value: cap as number, label: String(cap) }))}
                      onChange={(value) => void updateSettings({ fpsCap: value })}
                    />
                  </div>
                  <div className="panel-foot">
                    <span className="hint" style={{ margin: 0 }}>
                      Restore defaults: pause on fullscreen, battery, lock and remote. 30 FPS.
                    </span>
                    <button type="button" className="btn small" onClick={() => void restoreDefaults()}>
                      Restore defaults
                    </button>
                  </div>
                </div>
              </div>
            ) : null}

            {tab === 'general' ? (
              <div role="tabpanel" id="panel-general" aria-labelledby="tab-general">
                <div className="panel">
                  <h3>Windows</h3>
                  <Toggle
                    label="Start with Windows"
                    hint="Off by default. Starts Vela hidden to the tray."
                    checked={settings.autostart}
                    onChange={(next) => void updateSettings({ autostart: next })}
                  />
                  <Toggle
                    label="Pause all wallpapers"
                    hint="Session only. It does not change the automatic pause rules."
                    checked={sessionPaused}
                    onChange={(next) => void setPaused(next)}
                  />
                  <Toggle
                    label="Mute audio"
                    hint="Silences audio from the display that plays it."
                    checked={settings.muted}
                    onChange={(next) => void updateSettings({ muted: next })}
                  />
                </div>
                <div className="panel">
                  <h3>Help</h3>
                  <p className="hint">
                    The welcome tour takes 60 seconds. It applies a sample pack and sets the power-saving defaults
                    again.
                  </p>
                  <div>
                    <button type="button" className="btn" onClick={() => void updateSettings({ onboardingDone: false })}>
                      Show welcome again
                    </button>
                  </div>
                </div>
              </div>
            ) : null}

            {tab === 'storage' ? (
              <div role="tabpanel" id="panel-storage" aria-labelledby="tab-storage">
                <div className="panel">
                  <h3>Where files live</h3>
                  <div className="kv">
                    <span>Library database</span>
                    <span className="tnum">%LOCALAPPDATA%\Vela\library.db</span>
                  </div>
                  <div className="kv">
                    <span>Wallpaper files</span>
                    <span className="tnum">%LOCALAPPDATA%\Vela\library\&lt;id&gt;\</span>
                  </div>
                  <div className="kv">
                    <span>Preview cache</span>
                    <span className="tnum">%LOCALAPPDATA%\Vela\cache\previews\</span>
                  </div>
                  <div className="kv">
                    <span>Logs</span>
                    <span className="tnum">%LOCALAPPDATA%\Vela\logs\vela.log</span>
                  </div>
                  <p className="hint" style={{ marginTop: 8 }}>
                    No admin rights, no Windows service, no driver and no firewall rule. Data stays on this PC.
                  </p>
                </div>
                <div className="panel">
                  <h3>Library size</h3>
                  <div className="kv">
                    <span>Wallpapers</span>
                    <span className="tnum">{wallpapers.length}</span>
                  </div>
                  <div className="kv">
                    <span>Playlists</span>
                    <span className="tnum">{playlists.length}</span>
                  </div>
                  <div style={{ display: 'flex', gap: 8, marginTop: 10, flexWrap: 'wrap' }}>
                    <button type="button" className="btn" onClick={() => void importByPicker()}>
                      Import files
                    </button>
                    <button type="button" className="btn" onClick={() => void openLogs()}>
                      Open logs folder
                    </button>
                  </div>
                  <p className="hint" style={{ marginTop: 10 }}>
                    Uninstalling removes the app and its autostart entry, then asks whether to keep the library.
                  </p>
                </div>
              </div>
            ) : null}

            {tab === 'about' ? (
              <div role="tabpanel" id="panel-about" aria-labelledby="tab-about">
                <div className="panel">
                  <h3>Vela {appVersion}</h3>
                  <p className="hint">
                    Live wallpaper studio for Windows 10 and 11. Free to build, free to run, free to share. No
                    account, ads, telemetry, trial, license key or paid service.
                  </p>
                  <div className="kv">
                    <span>License</span>
                    <span>GPL-3.0-or-later</span>
                  </div>
                  <div className="kv">
                    <span>Build</span>
                    <span>{isMockMode ? 'Browser preview (mock Core)' : 'Windows desktop build'}</span>
                  </div>
                  <p className="hint" style={{ marginTop: 8 }}>
                    Vela is an independent clean-room project. It is not affiliated with Wallpaper Engine and uses
                    no code or assets from it.
                  </p>
                </div>
                <div className="panel">
                  <h3>Licenses</h3>
                  <p className="hint">Every dependency and bundled pack, with its license.</p>
                  <div className="license-list">
                    {LICENSES.map(([name, license]) => (
                      <div key={name}>
                        <span>{name}</span>
                        <span>{license}</span>
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            ) : null}
          </div>
        </div>
      </main>
    </div>
  );
}
