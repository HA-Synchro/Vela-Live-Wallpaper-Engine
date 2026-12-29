interface ToggleProps {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}

export function Toggle({ label, hint, checked, onChange }: ToggleProps) {
  return (
    <button
      type="button"
      className="toggle"
      role="switch"
      aria-checked={checked}
      onClick={() => onChange(!checked)}
    >
      <span className="toggle-text">
        <span>{label}</span>
        {hint ? <span className="toggle-hint">{hint}</span> : null}
      </span>
      <span className={`switch${checked ? ' on' : ''}`} aria-hidden="true" />
    </button>
  );
}

interface SegmentedProps<T extends string | number> {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (next: T) => void;
  disabled?: boolean;
}

export function Segmented<T extends string | number>({ label, value, options, onChange, disabled }: SegmentedProps<T>) {
  return (
    <div className="segmented" role="radiogroup" aria-label={label}>
      {options.map((option) => (
        <button
          key={String(option.value)}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          disabled={disabled}
          className={option.value === value ? 'active' : ''}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

interface StatusPillProps {
  state: 'idle' | 'starting' | 'playing' | 'paused' | 'error';
  label?: string;
}

const STATE_TEXT: Record<StatusPillProps['state'], string> = {
  idle: 'Idle',
  starting: 'Starting',
  playing: 'Live',
  paused: 'Paused',
  error: 'Error',
};

export function StatusPill({ state, label }: StatusPillProps) {
  const tone = state === 'playing' ? '' : state === 'paused' || state === 'starting' ? ' paused' : state === 'error' ? ' error' : ' muted';
  return (
    <span className={`pill${tone}`}>
      <span className={`dot${state === 'playing' ? '' : ` ${state}`}`} aria-hidden="true" style={{ width: 6, height: 6 }} />
      {label ?? STATE_TEXT[state]}
    </span>
  );
}
