import { AlertTriangle, Download, FolderOpen, Star, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { useVela } from '../store';
import { describeFacts, formatFps, formatSpeed, formatDuration } from '../lib/format';
import type { PackProperty, Wallpaper } from '../lib/types';
import { Segmented, Toggle } from './Controls';
import { WallpaperPreview } from './Preview';
import { coverBadge } from './WallpaperCard';
import { sanitizePropertyValue } from '../lib/validation';
import { surfaceStateText } from '../lib/status';

function PropertyField({
  property,
  value,
  onChange,
}: {
  property: PackProperty;
  value: unknown;
  onChange: (next: unknown) => void;
}) {
  const id = `prop-${property.key}`;
  switch (property.type) {
    case 'range': {
      const numeric = typeof value === 'number' && Number.isFinite(value) ? value : Number(property.default ?? property.min ?? 0);
      return (
        <div className="field">
          <div className="field-row">
            <label className="field-label" htmlFor={id}>
              {property.label}
            </label>
            <span className="field-value tnum">
              {property.key === 'speed' || property.key === 'wind' || property.key === 'mist' || property.key === 'drift'
                ? formatSpeed(numeric)
                : `${numeric}${property.unit ?? ''}`}
            </span>
          </div>
          <input
            id={id}
            className="range"
            type="range"
            min={property.min ?? 0}
            max={property.max ?? 1}
            step={property.step ?? 0.01}
            value={numeric}
            onChange={(event) => onChange(sanitizePropertyValue(property, Number(event.target.value)))}
          />
        </div>
      );
    }
    case 'toggle': {
      const checked = typeof value === 'boolean' ? value : Boolean(property.default);
      return <Toggle label={property.label} checked={checked} onChange={(next) => onChange(next)} />;
    }
    case 'color': {
      const color = typeof value === 'string' && /^#[0-9a-fA-F]{6}$/.test(value) ? value : String(property.default ?? '#7C6CFF');
      return (
        <div className="field field-row">
          <label className="field-label" htmlFor={id}>
            {property.label}
          </label>
          <input
            id={id}
            className="color-input"
            type="color"
            value={color}
            onChange={(event) => onChange(event.target.value.toUpperCase())}
          />
        </div>
      );
    }
    case 'select': {
      const options = property.options ?? [];
      const current = options.some((o) => o.value === value) ? String(value) : (options[0]?.value ?? '');
      return (
        <div className="field">
          <label className="field-label" htmlFor={id}>
            {property.label}
          </label>
          <select id={id} className="text-input" value={current} onChange={(event) => onChange(event.target.value)}>
            {options.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </div>
      );
    }
    default:
      return null;
  }
}

function MissingNotice({ wallpaper }: { wallpaper: Wallpaper }) {
  const locate = useVela((s) => s.locateWallpaper);
  const requestRemove = useVela((s) => s.requestRemove);
  return (
    <div className="feedback error" role="alert">
      <div className="feedback-row">
        <AlertTriangle size={14} aria-hidden="true" />
        File missing
      </div>
      <div>The file for this wallpaper is no longer where Vela left it. Link it again or remove the card.</div>
      <div style={{ display: 'flex', gap: 8 }}>
        <button type="button" className="btn small" onClick={() => void locate(wallpaper.id)}>
          <FolderOpen size={13} aria-hidden="true" />
          Locate
        </button>
        <button type="button" className="btn small danger" onClick={() => requestRemove(wallpaper.id)}>
          Remove
        </button>
      </div>
    </div>
  );
}

export function Inspector() {
  const wallpapers = useVela((s) => s.wallpapers);
  const selectedId = useVela((s) => s.selectedId);
  const displays = useVela((s) => s.displays);
  const assignments = useVela((s) => s.assignments);
  const lastDisplayKey = useVela((s) => s.lastDisplayKey);
  const applying = useVela((s) => s.applying);
  const inspectorError = useVela((s) => s.inspectorError);
  const lastAction = useVela((s) => s.lastAction);
  const host = useVela((s) => s.host);
  const sessionPaused = useVela((s) => s.sessionPaused);
  const applySelected = useVela((s) => s.applySelected);
  const retryApply = useVela((s) => s.retryApply);
  const toggleFavorite = useVela((s) => s.toggleFavorite);
  const exportPack = useVela((s) => s.exportPack);
  const requestRemove = useVela((s) => s.requestRemove);
  const setProperty = useVela((s) => s.setProperty);
  const setDisplayOptions = useVela((s) => s.setDisplayOptions);
  const openLogs = useVela((s) => s.openLogs);

  const [hoverPreview, setHoverPreview] = useState(false);

  const wallpaper = wallpapers.find((w) => w.id === selectedId) ?? null;
  if (!wallpaper) {
    return (
      <aside className="inspector" aria-label="Inspector">
        <div className="feedback" style={{ marginTop: 0 }}>
          <div className="feedback-row">Nothing selected</div>
          <div>Select a wallpaper to see its preview and controls.</div>
        </div>
      </aside>
    );
  }

  const display = displays.find((d) => d.key === lastDisplayKey) ?? displays.find((d) => d.primary) ?? displays[0];
  const assignment = display ? assignments.find((a) => a.displayKey === display.key) : undefined;
  const surface = display ? host.surfaces.find((s) => s.displayKey === display.key) : undefined;
  const activeHere = assignment?.wallpaperId === wallpaper.id;
  const busy = applying === 'applying';

  const metaParts: string[] = [];
  if (wallpaper.kind === 'web') {
    metaParts.push(coverBadge(wallpaper));
    if (wallpaper.width && wallpaper.height) metaParts.push(`${wallpaper.width} × ${wallpaper.height}`);
  } else {
    metaParts.push(describeFacts({ kind: wallpaper.kind, width: wallpaper.width, height: wallpaper.height, durationMs: wallpaper.durationMs }));
    if (wallpaper.durationMs) metaParts.push(formatDuration(wallpaper.durationMs));
  }
  if (wallpaper.author) metaParts.push(`by ${wallpaper.author}`);
  if (wallpaper.license) metaParts.push(wallpaper.license);

  const live = wallpaper.kind === 'web' ? true : hoverPreview && (wallpaper.kind === 'video' || wallpaper.kind === 'gif');

  return (
    <aside className="inspector" aria-label="Inspector">
      <div
        className="inspector-preview"
        onMouseEnter={() => setHoverPreview(true)}
        onMouseLeave={() => setHoverPreview(false)}
      >
        <WallpaperPreview wallpaper={wallpaper} live={live} variant="inspector" />
        {!activeHere ? null : (
          <span className="pill cover-live">
            <span className="dot" style={{ width: 6, height: 6 }} aria-hidden="true" />
            On {display?.name ?? 'display'}
          </span>
        )}
      </div>

      <div>
        <h2 className="inspector-title">{wallpaper.title}</h2>
        <div className="inspector-meta">{metaParts.join(' · ')}</div>
      </div>

      <div>
        <button
          type="button"
          className="btn primary block"
          disabled={busy || !display || wallpaper.missing}
          onClick={() => void applySelected()}
        >
          {busy ? 'Applying…' : display ? `Apply to ${display.name}` : 'No display found'}
        </button>
      </div>

      <div className="inspector-actions">
        <button
          type="button"
          className="btn icon"
          aria-label={wallpaper.favorite ? 'Remove from favorites' : 'Add to favorites'}
          aria-pressed={wallpaper.favorite}
          title="Favorite"
          onClick={() => void toggleFavorite(wallpaper.id)}
        >
          <Star size={16} fill={wallpaper.favorite ? 'currentColor' : 'none'} aria-hidden="true" />
        </button>
        <button
          type="button"
          className="btn icon"
          aria-label={`Export ${wallpaper.title} as a .vela pack`}
          title="Export .vela"
          disabled={wallpaper.missing}
          onClick={() => void exportPack(wallpaper.id)}
        >
          <Download size={16} aria-hidden="true" />
        </button>
        <button
          type="button"
          className="btn icon danger"
          aria-label={`Remove ${wallpaper.title}`}
          title="Remove"
          onClick={() => requestRemove(wallpaper.id)}
        >
          <Trash2 size={16} aria-hidden="true" />
        </button>
        <span style={{ flex: 1 }} />
        {wallpaper.kind !== 'web' && wallpaper.durationMs ? (
          <span className="field-value tnum">{formatDuration(wallpaper.durationMs)}</span>
        ) : null}
      </div>

      {wallpaper.missing ? <MissingNotice wallpaper={wallpaper} /> : null}

      {!display ? null : (
        <div className="inspector-section">
          <div className="field-row">
            <span className="field-label">Fit on {display.name}</span>
            <Segmented
              label="Fit mode"
              value={assignment?.fit ?? 'cover'}
              options={[
                { value: 'cover', label: 'Fill' },
                { value: 'contain', label: 'Fit' },
                { value: 'stretch', label: 'Stretch' },
              ]}
              onChange={(value) => {
                if (assignment) void setDisplayOptions(display.key, { fit: value });
              }}
            />
          </div>
          {!assignment ? (
            <div className="field-value">Apply a wallpaper to this display to change its fit and playback.</div>
          ) : null}
        </div>
      )}

      {wallpaper.kind === 'web' ? (
        <div className="inspector-section">
          <div className="section-label">Properties</div>
          {wallpaper.properties.length === 0 ? (
            <div className="field-value">This pack has no controls.</div>
          ) : (
            wallpaper.properties.map((property) => (
              <PropertyField
                key={property.key}
                property={property}
                value={wallpaper.values[property.key]}
                onChange={(next) => void setProperty(wallpaper.id, property.key, next)}
              />
            ))
          )}
        </div>
      ) : (
        <div className="inspector-section">
          <div className="section-label">Playback</div>
          <Toggle
            label="Loop"
            hint="Restart when the end is reached."
            checked={assignment?.looped ?? true}
            onChange={(next) => {
              if (assignment) void setDisplayOptions(display!.key, { looped: next });
            }}
          />
          <Toggle
            label={`Play audio on ${display?.name ?? 'this display'}`}
            hint="Only one display plays audio."
            checked={assignment?.audio ?? false}
            onChange={(next) => {
              if (assignment) void setDisplayOptions(display!.key, { audio: next });
            }}
          />
          <div className="field-row">
            <span className="field-label">Frame-rate cap</span>
            <span className="field-value tnum">{formatFps(assignment?.fpsCap ?? 30)}</span>
          </div>
        </div>
      )}

      {inspectorError ? (
        <div className="feedback error" role="alert">
          <div className="feedback-row">
            <AlertTriangle size={14} aria-hidden="true" />
            {inspectorError.message}
          </div>
          {inspectorError.detail ? <div>{inspectorError.detail}</div> : null}
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            {inspectorError.retryable ? (
              <button type="button" className="btn small" onClick={() => void retryApply()}>
                Try again
              </button>
            ) : null}
            <button type="button" className="btn small ghost" onClick={() => void openLogs()}>
              Open logs
            </button>
          </div>
        </div>
      ) : (
        <div className="feedback">
          <div className="feedback-row">
            <span
              className={`dot${surface?.state === 'playing' ? '' : surface?.state === 'error' ? ' error' : surface?.state === 'paused' ? ' paused' : ' idle'}`}
              aria-hidden="true"
            />
            {surface ? surfaceStateText(surface, sessionPaused) : 'Ready'}
          </div>
          <div>
            {lastAction ??
              (activeHere
                ? `${wallpaper.title} is on ${display?.name ?? 'the display'}.`
                : 'Changes apply live and are saved per wallpaper.')}
          </div>
        </div>
      )}

    </aside>
  );
}
