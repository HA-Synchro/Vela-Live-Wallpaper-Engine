import { ArrowDown, ArrowUp, Plus, Trash2, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { Toggle } from '../components/Controls';
import { Poster } from '../components/Preview';
import { cardFacts } from '../components/WallpaperCard';
import { describeError } from '../lib/errors';
import { formatInterval } from '../lib/format';
import { validatePlaylistInput } from '../lib/validation';
import type { Playlist } from '../lib/types';
import { useVela } from '../store';

const INTERVAL_PRESETS = [5, 10, 15, 30, 45, 60, 120, 180, 360, 720, 1440];

export function PlaylistsScreen() {
  const playlists = useVela((s) => s.playlists);
  const wallpapers = useVela((s) => s.wallpapers);
  const displays = useVela((s) => s.displays);
  const lastDisplayKey = useVela((s) => s.lastDisplayKey);
  const playlistDraftId = useVela((s) => s.playlistDraftId);
  const setPlaylistDraft = useVela((s) => s.setPlaylistDraft);
  const savePlaylist = useVela((s) => s.savePlaylist);
  const applyPlaylist = useVela((s) => s.applyPlaylist);
  const requestDeletePlaylist = useVela((s) => s.requestDeletePlaylist);

  const [name, setName] = useState('');
  const [intervalMin, setIntervalMin] = useState(15);
  const [shuffle, setShuffle] = useState(false);
  const [items, setItems] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [applying, setApplying] = useState(false);
  const autoPicked = useRef(false);

  const targetDefault = lastDisplayKey ?? displays.find((d) => d.primary)?.key ?? displays[0]?.key ?? '';
  const [targetKey, setTargetKey] = useState(targetDefault);

  useEffect(() => {
    if (!targetKey && targetDefault) setTargetKey(targetDefault);
  }, [targetDefault, targetKey]);

  // On first visit, open the first playlist if there is one.
  useEffect(() => {
    if (!autoPicked.current && playlistDraftId === null && playlists.length > 0) {
      autoPicked.current = true;
      setPlaylistDraft(playlists[0].id);
    }
  }, [playlistDraftId, playlists, setPlaylistDraft]);

  // Load the selected playlist into the editor whenever the selection changes.
  useEffect(() => {
    const playlist = playlists.find((p) => p.id === playlistDraftId) ?? null;
    setName(playlist?.name ?? '');
    setIntervalMin(Math.max(1, Math.round((playlist?.intervalSec ?? 900) / 60)));
    setShuffle(playlist?.shuffle ?? false);
    setItems(playlist?.items.map((item) => item.wallpaperId) ?? []);
    setError(null);
    // Only react to a change of selection; saving keeps the local draft.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playlistDraftId]);

  const selectedExists = playlistDraftId !== null && playlists.some((p) => p.id === playlistDraftId);
  const targetDisplay = displays.find((d) => d.key === targetKey) ?? displays[0];
  const addable = wallpapers.filter((w) => !items.includes(w.id));
  const intervalOptions = INTERVAL_PRESETS.includes(intervalMin)
    ? INTERVAL_PRESETS
    : [...INTERVAL_PRESETS, intervalMin].sort((a, b) => a - b);

  const newPlaylist = () => {
    autoPicked.current = true;
    setPlaylistDraft(null);
    setName('');
    setIntervalMin(15);
    setShuffle(false);
    setItems([]);
    setError(null);
  };

  const selectPlaylist = (playlist: Playlist) => {
    autoPicked.current = true;
    setPlaylistDraft(playlist.id);
  };

  const moveItem = (index: number, delta: number) => {
    const next = [...items];
    const target = index + delta;
    if (target < 0 || target >= next.length) return;
    [next[index], next[target]] = [next[target], next[index]];
    setItems(next);
  };

  const save = async (): Promise<Playlist | null> => {
    setError(null);
    const input = {
      id: selectedExists ? playlistDraftId : null,
      name,
      intervalSec: intervalMin * 60,
      shuffle,
      items,
    };
    const check = validatePlaylistInput(input);
    if (!check.ok) {
      setError(check.errors[0]);
      return null;
    }
    try {
      return await savePlaylist(input);
    } catch (caught) {
      setError(describeError(caught));
      return null;
    }
  };

  const applyToDisplay = async () => {
    if (!targetKey) {
      setError('No display was found. Open Displays and click Detect again.');
      return;
    }
    setApplying(true);
    const saved = await save();
    if (saved) {
      await applyPlaylist(targetKey, saved.id);
    }
    setApplying(false);
  };

  return (
    <div className="workspace single">
      <main className="main" aria-label="Playlists">
        <div className="screen-head">
          <div>
            <h1 className="page-title">Playlists</h1>
            <p className="page-sub">
              Build a queue, pick a rotation interval, then apply it to a display.
            </p>
          </div>
          <button type="button" className="btn" onClick={newPlaylist}>
            <Plus size={15} aria-hidden="true" />
            New playlist
          </button>
        </div>

        <div className="playlist-layout">
          <section className="playlist-list" aria-label="Your playlists">
            <div className="section-label">Your playlists</div>
            {playlists.length === 0 ? (
              <div className="field-value">No playlists yet. Click New playlist to build one.</div>
            ) : (
              playlists.map((playlist) => (
                <button
                  key={playlist.id}
                  type="button"
                  className={`playlist-row${playlist.id === playlistDraftId ? ' selected' : ''}`}
                  aria-pressed={playlist.id === playlistDraftId}
                  onClick={() => selectPlaylist(playlist)}
                >
                  <span>
                    <strong>{playlist.name}</strong>
                    <br />
                    <small>
                      {playlist.items.length} {playlist.items.length === 1 ? 'item' : 'items'} · {formatInterval(playlist.intervalSec)}
                      {playlist.shuffle ? ' · Shuffle' : ''}
                    </small>
                  </span>
                </button>
              ))
            )}
          </section>

          <section className="playlist-editor" aria-label="Playlist editor">
            <div className="section-label">{selectedExists ? 'Edit playlist' : 'New playlist'}</div>
            <div className="field">
              <label className="field-label" htmlFor="playlist-name">
                Name
              </label>
              <input
                id="playlist-name"
                className="text-input"
                type="text"
                maxLength={80}
                placeholder="Evening Flow"
                value={name}
                onChange={(event) => setName(event.target.value)}
              />
            </div>

            <div className="field">
              <label className="field-label" htmlFor="playlist-add">
                Wallpapers in order
              </label>
              {items.length === 0 ? (
                <div className="field-value">The queue is empty. Add at least one wallpaper.</div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  {items.map((id, index) => {
                    const wallpaper = wallpapers.find((w) => w.id === id);
                    return (
                      <div key={id} className="queue-item">
                        <div className="queue-thumb">
                          <Poster id={id} />
                        </div>
                        <div className="queue-text">
                          <strong>{wallpaper?.title ?? id}</strong>
                          <span>{wallpaper ? cardFacts(wallpaper) : 'Missing from library'}</span>
                        </div>
                        <div className="queue-actions">
                          <button
                            type="button"
                            className="btn icon small"
                            aria-label={`Move ${wallpaper?.title ?? id} up`}
                            disabled={index === 0}
                            onClick={() => moveItem(index, -1)}
                          >
                            <ArrowUp size={13} aria-hidden="true" />
                          </button>
                          <button
                            type="button"
                            className="btn icon small"
                            aria-label={`Move ${wallpaper?.title ?? id} down`}
                            disabled={index === items.length - 1}
                            onClick={() => moveItem(index, 1)}
                          >
                            <ArrowDown size={13} aria-hidden="true" />
                          </button>
                          <button
                            type="button"
                            className="btn icon small ghost"
                            aria-label={`Remove ${wallpaper?.title ?? id} from the playlist`}
                            onClick={() => setItems(items.filter((item) => item !== id))}
                          >
                            <X size={14} aria-hidden="true" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
              <select
                id="playlist-add"
                className="select"
                aria-label="Add a wallpaper to the playlist"
                value=""
                disabled={addable.length === 0}
                onChange={(event) => {
                  if (event.target.value) setItems([...items, event.target.value]);
                }}
              >
                <option value="">{addable.length === 0 ? 'Every wallpaper is in this playlist' : 'Add a wallpaper…'}</option>
                {addable.map((wallpaper) => (
                  <option key={wallpaper.id} value={wallpaper.id}>
                    {wallpaper.title}
                  </option>
                ))}
              </select>
            </div>

            {error ? (
              <div className="feedback error" role="alert">
                <div className="feedback-row">{error}</div>
              </div>
            ) : null}

            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <button type="button" className="btn" onClick={() => void save()}>
                Save playlist
              </button>
              {selectedExists ? (
                <button
                  type="button"
                  className="btn danger"
                  onClick={() => requestDeletePlaylist(playlistDraftId as string)}
                >
                  <Trash2 size={14} aria-hidden="true" />
                  Delete
                </button>
              ) : null}
            </div>
          </section>

          <section className="playlist-items" aria-label="Rotation and apply">
            <div className="section-label">Rotation</div>
            <div className="field">
              <label className="field-label" htmlFor="playlist-interval">
                Rotate every
              </label>
              <select
                id="playlist-interval"
                className="select"
                value={intervalMin}
                onChange={(event) => setIntervalMin(Number(event.target.value))}
              >
                {intervalOptions.map((minutes) => (
                  <option key={minutes} value={minutes}>
                    {formatInterval(minutes * 60)}
                  </option>
                ))}
              </select>
              <span className="field-value">From 5 minutes to 24 hours.</span>
            </div>
            <Toggle
              label="Shuffle"
              hint="Pick the next wallpaper at random. Next in the tray follows the same queue."
              checked={shuffle}
              onChange={setShuffle}
            />
            <div className="field">
              <label className="field-label" htmlFor="playlist-target">
                Display
              </label>
              <select
                id="playlist-target"
                className="select"
                value={targetKey}
                onChange={(event) => setTargetKey(event.target.value)}
              >
                {displays.map((display) => (
                  <option key={display.key} value={display.key}>
                    {display.name} · {display.width} × {display.height}
                  </option>
                ))}
              </select>
            </div>
            <button
              type="button"
              className="btn primary block"
              disabled={applying || !targetDisplay}
              onClick={() => void applyToDisplay()}
            >
              {applying ? 'Applying…' : `Apply to ${targetDisplay?.name ?? 'display'}`}
            </button>
            <span className="field-value">Rotation runs while Vela is in the tray.</span>
          </section>
        </div>
      </main>
    </div>
  );
}
