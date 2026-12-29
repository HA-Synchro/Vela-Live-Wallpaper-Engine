import { Search, Star, Upload } from 'lucide-react';
import { useEffect, useMemo, useRef } from 'react';

import { Hero } from '../components/Hero';
import { Inspector } from '../components/Inspector';
import { Poster } from '../components/Preview';
import { WallpaperCard } from '../components/WallpaperCard';
import { countFavorites, filterWallpapers } from '../lib/libraryFilter';
import { SAMPLES } from '../lib/samples';
import type { WallpaperKind } from '../lib/types';
import { useVela } from '../store';

const KIND_FILTERS: { value: WallpaperKind | 'all'; label: string }[] = [
  { value: 'all', label: 'All' },
  { value: 'web', label: 'Web' },
  { value: 'video', label: 'Video' },
  { value: 'image', label: 'Image' },
  { value: 'gif', label: 'GIF' },
];

function EmptyLibrary() {
  const importByPicker = useVela((s) => s.importByPicker);
  const importing = useVela((s) => s.importing);
  const wallpapers = useVela((s) => s.wallpapers);
  const displays = useVela((s) => s.displays);
  const lastDisplayKey = useVela((s) => s.lastDisplayKey);
  const applyWallpaperTo = useVela((s) => s.applyWallpaperTo);
  const select = useVela((s) => s.select);
  const setRoute = useVela((s) => s.setRoute);

  const trySample = () => {
    const sample = wallpapers.find((w) => w.id === 'aurora-drift') ?? wallpapers[0];
    if (!sample) {
      setRoute('explore');
      return;
    }
    select(sample.id);
    const displayKey = lastDisplayKey ?? displays.find((d) => d.primary)?.key ?? displays[0]?.key;
    if (displayKey && !sample.missing) void applyWallpaperTo(sample.id, displayKey);
  };

  return (
    <>
      <div className="empty-drop">
        <h2>Bring your first wallpaper in</h2>
        <p>
          Drop a video, GIF, image or web pack anywhere in this window. Vela copies it into the library, makes a
          preview and keeps the original file untouched.
        </p>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', justifyContent: 'center' }}>
          <button type="button" className="btn primary large" disabled={importing} onClick={() => void importByPicker()}>
            <Upload size={16} aria-hidden="true" />
            {importing ? 'Importing…' : 'Import files'}
          </button>
          <button type="button" className="btn large" onClick={trySample}>
            Try a sample
          </button>
        </div>
        <p style={{ fontSize: 12 }}>MP4, WebM, GIF, WebP, PNG, JPG and .vela packs are supported.</p>
      </div>
      <div>
        <div className="section-title" style={{ marginBottom: 8 }}>
          Included samples
        </div>
        <div className="empty-samples">
          {SAMPLES.slice(0, 4).map((sample) => (
            <button
              key={sample.id}
              type="button"
              className="card"
              onClick={() => {
                if (wallpapers.some((w) => w.id === sample.id)) {
                  select(sample.id);
                } else {
                  setRoute('explore');
                }
              }}
            >
              <div className="card-cover">
                <Poster id={sample.id} />
                <div className="cover-badges">
                  <span className="badge">{sample.badge}</span>
                </div>
              </div>
              <div className="card-body">
                <span className="card-title">{sample.title}</span>
                <span className="card-facts">Web · CC0</span>
              </div>
            </button>
          ))}
        </div>
      </div>
    </>
  );
}

export function LibraryScreen() {
  const wallpapers = useVela((s) => s.wallpapers);
  const filter = useVela((s) => s.filter);
  const setFilter = useVela((s) => s.setFilter);
  const selectedId = useVela((s) => s.selectedId);
  const select = useVela((s) => s.select);
  const assignments = useVela((s) => s.assignments);
  const displays = useVela((s) => s.displays);
  const lastDisplayKey = useVela((s) => s.lastDisplayKey);
  const importByPicker = useVela((s) => s.importByPicker);
  const importing = useVela((s) => s.importing);
  const applyWallpaperTo = useVela((s) => s.applyWallpaperTo);
  const toggleFavorite = useVela((s) => s.toggleFavorite);
  const requestRemove = useVela((s) => s.requestRemove);
  const locateWallpaper = useVela((s) => s.locateWallpaper);
  const pushToast = useVela((s) => s.pushToast);

  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const focusSearch = () => {
      searchRef.current?.focus();
      searchRef.current?.select();
    };
    window.addEventListener('vela-focus-search', focusSearch);
    return () => window.removeEventListener('vela-focus-search', focusSearch);
  }, []);

  const visible = useMemo(
    () =>
      filterWallpapers(wallpapers, {
        text: filter.text,
        kind: filter.kind,
        favoriteOnly: filter.favoriteOnly,
        sort: filter.sort,
      }),
    [wallpapers, filter],
  );

  const favorites = countFavorites(wallpapers);
  const liveIds = useMemo(() => {
    const ids = new Set<string>();
    for (const assignment of assignments) {
      if (assignment.wallpaperId) ids.add(assignment.wallpaperId);
    }
    return ids;
  }, [assignments]);

  const quickApply = (id: string) => {
    const displayKey = lastDisplayKey ?? displays.find((d) => d.primary)?.key ?? displays[0]?.key;
    if (!displayKey) {
      pushToast('error', 'No display was found. Open Displays and click Detect again.');
      return;
    }
    void applyWallpaperTo(id, displayKey);
  };

  return (
    <div className="workspace">
      <main className="main" aria-label="Library">
        <div className="screen-head">
          <div>
            <h1 className="page-title">Library</h1>
            <p className="page-sub">
              {wallpapers.length} {wallpapers.length === 1 ? 'wallpaper' : 'wallpapers'} · {favorites}{' '}
              {favorites === 1 ? 'favorite' : 'favorites'}
            </p>
          </div>
          <button type="button" className="btn" disabled={importing} onClick={() => void importByPicker()}>
            <Upload size={15} aria-hidden="true" />
            {importing ? 'Importing…' : 'Import'}
          </button>
        </div>

        {wallpapers.length === 0 ? (
          <EmptyLibrary />
        ) : (
          <>
            <Hero />

            <div className="library-toolbar">
              <label className="search">
                <Search size={15} aria-hidden="true" />
                <input
                  ref={searchRef}
                  type="search"
                  placeholder="Search wallpapers"
                  aria-label="Search wallpapers"
                  value={filter.text}
                  onChange={(event) => setFilter({ text: event.target.value })}
                />
                <kbd>Ctrl F</kbd>
              </label>
              <div className="chip-row" role="group" aria-label="Filter by type">
                {KIND_FILTERS.map((option) => (
                  <button
                    key={option.value}
                    type="button"
                    className={`chip${filter.kind === option.value ? ' active' : ''}`}
                    aria-pressed={filter.kind === option.value}
                    onClick={() => setFilter({ kind: option.value })}
                  >
                    {option.label}
                  </button>
                ))}
                <button
                  type="button"
                  className={`chip${filter.favoriteOnly ? ' active' : ''}`}
                  aria-pressed={filter.favoriteOnly}
                  onClick={() => setFilter({ favoriteOnly: !filter.favoriteOnly })}
                >
                  <Star size={13} aria-hidden="true" />
                  Favorites
                </button>
              </div>
              <select
                className="select"
                aria-label="Sort wallpapers"
                value={filter.sort}
                onChange={(event) => setFilter({ sort: event.target.value as typeof filter.sort })}
              >
                <option value="recent">Recent</option>
                <option value="title">Title</option>
                <option value="duration">Duration</option>
              </select>
            </div>

            <div>
              <div className="section-title" style={{ marginBottom: 10 }}>
                {filter.text || filter.kind !== 'all' || filter.favoriteOnly
                  ? `${visible.length} ${visible.length === 1 ? 'result' : 'results'}`
                  : 'Your wallpapers'}
              </div>
              {visible.length === 0 ? (
                <div className="feedback" style={{ marginTop: 0 }}>
                  <div>No wallpapers match your search or filters.</div>
                  <div>
                    <button
                      type="button"
                      className="link"
                      onClick={() => setFilter({ text: '', kind: 'all', favoriteOnly: false })}
                    >
                      Clear filters
                    </button>
                  </div>
                </div>
              ) : (
                <div className="wallpaper-grid">
                  {visible.map((wallpaper) => (
                    <WallpaperCard
                      key={wallpaper.id}
                      wallpaper={wallpaper}
                      selected={wallpaper.id === selectedId}
                      liveOn={liveIds.has(wallpaper.id)}
                      onSelect={() => select(wallpaper.id)}
                      onApply={() => quickApply(wallpaper.id)}
                      onToggleFavorite={() => void toggleFavorite(wallpaper.id)}
                      onLocate={() => void locateWallpaper(wallpaper.id)}
                      onRemove={() => requestRemove(wallpaper.id)}
                    />
                  ))}
                </div>
              )}
            </div>
          </>
        )}
      </main>
      <Inspector />
    </div>
  );
}
