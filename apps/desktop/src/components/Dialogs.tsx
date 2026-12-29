import { AlertTriangle, Monitor } from 'lucide-react';

import { useVela } from '../store';
import { Dialog } from './Dialog';

/** All modal dialogs: remove confirm, web pack consent, display picker, error. */
export function Dialogs() {
  const dialog = useVela((s) => s.dialog);
  const closeDialog = useVela((s) => s.closeDialog);
  const wallpapers = useVela((s) => s.wallpapers);
  const displays = useVela((s) => s.displays);
  const confirmRemove = useVela((s) => s.confirmRemove);
  const consentAndApply = useVela((s) => s.consentAndApply);
  const chooseDisplayFor = useVela((s) => s.chooseDisplayFor);
  const retryApply = useVela((s) => s.retryApply);
  const deletePlaylist = useVela((s) => s.deletePlaylist);
  const playlists = useVela((s) => s.playlists);
  const openLogs = useVela((s) => s.openLogs);

  if (!dialog) return null;

  if (dialog.kind === 'confirm-remove') {
    const wallpaper = wallpapers.find((w) => w.id === dialog.id);
    return (
      <Dialog title="Remove wallpaper?" onClose={closeDialog}>
        <p>
          {wallpaper ? `“${wallpaper.title}”` : 'This wallpaper'} will be removed from your library and its files
          will be deleted from this PC. Displays that use it are cleared.
        </p>
        <div className="dialog-actions">
          <button type="button" className="btn ghost" onClick={closeDialog}>
            Cancel
          </button>
          <button type="button" className="btn danger" onClick={() => void confirmRemove(dialog.id)}>
            Remove
          </button>
        </div>
      </Dialog>
    );
  }

  if (dialog.kind === 'confirm-delete-playlist') {
    const playlist = playlists.find((p) => p.id === dialog.id);
    return (
      <Dialog title="Delete playlist?" onClose={closeDialog}>
        <p>
          “{playlist?.name ?? 'This playlist'}” will be deleted. The wallpapers in it stay in your library. Displays
          that rotate this playlist stop rotating.
        </p>
        <div className="dialog-actions">
          <button type="button" className="btn ghost" onClick={closeDialog}>
            Cancel
          </button>
          <button
            type="button"
            className="btn danger"
            onClick={() => {
              closeDialog();
              void deletePlaylist(dialog.id);
            }}
          >
            Delete playlist
          </button>
        </div>
      </Dialog>
    );
  }

  if (dialog.kind === 'consent') {
    const wallpaper = wallpapers.find((w) => w.id === dialog.packId);
    const hosts = wallpaper?.network ?? [];
    return (
      <Dialog title="Run this pack?" onClose={closeDialog}>
        <p>This pack can run scripts in a sandbox. It cannot access your files.</p>
        <p>
          Network access:{' '}
          {hosts.length === 0 ? 'none.' : `only to ${hosts.join(', ')}.`}
        </p>
        <div className="dialog-actions">
          <button type="button" className="btn ghost" onClick={closeDialog}>
            Cancel
          </button>
          <button type="button" className="btn primary" onClick={() => void consentAndApply(dialog.packId)}>
            Run pack
          </button>
        </div>
      </Dialog>
    );
  }

  if (dialog.kind === 'display-picker') {
    const wallpaper = wallpapers.find((w) => w.id === dialog.wallpaperId);
    return (
      <Dialog title="Apply to which display?" onClose={closeDialog}>
        <p>Pick the screen that will show {wallpaper ? `“${wallpaper.title}”` : 'this wallpaper'}.</p>
        <div className="dialog-list">
          {displays.map((display) => (
            <button
              key={display.key}
              type="button"
              className="choice-btn"
              onClick={() => void chooseDisplayFor(dialog.wallpaperId, display.key)}
            >
              <Monitor size={18} aria-hidden="true" />
              <span>
                {display.name}
                <small>
                  {display.width} × {display.height} · {Math.round(display.scale * 100)}%
                  {display.primary ? ' · Primary' : ''}
                </small>
              </span>
            </button>
          ))}
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn ghost" onClick={closeDialog}>
            Cancel
          </button>
        </div>
      </Dialog>
    );
  }

  // Error dialog
  return (
    <Dialog title={dialog.title} onClose={closeDialog}>
      <p style={{ color: 'var(--text)', display: 'flex', gap: 8, alignItems: 'flex-start' }}>
        <AlertTriangle size={17} style={{ color: 'var(--danger)', flex: 'none', marginTop: 1 }} aria-hidden="true" />
        {dialog.message}
      </p>
      {dialog.detail ? <p>{dialog.detail}</p> : null}
      <div className="dialog-actions">
        <button
          type="button"
          className="btn ghost"
          onClick={() => {
            closeDialog();
            void openLogs();
          }}
        >
          Open logs
        </button>
        <button type="button" className="btn ghost" onClick={closeDialog}>
          Close
        </button>
        {dialog.retry ? (
          <button
            type="button"
            className="btn primary"
            onClick={() => {
              closeDialog();
              void retryApply();
            }}
          >
            Try again
          </button>
        ) : null}
      </div>
    </Dialog>
  );
}
