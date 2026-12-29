import { AlertTriangle, Check, Info, X } from 'lucide-react';

import { useVela } from '../store';

export function Toasts() {
  const toasts = useVela((s) => s.toasts);
  const dismiss = useVela((s) => s.dismissToast);

  if (toasts.length === 0) return null;

  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((toast) => (
        <div key={toast.id} className={`toast ${toast.kind}`}>
          <span style={{ color: toast.kind === 'error' ? 'var(--danger)' : toast.kind === 'success' ? 'var(--mint)' : 'var(--muted)', marginTop: 2 }} aria-hidden="true">
            {toast.kind === 'error' ? <AlertTriangle size={15} /> : toast.kind === 'success' ? <Check size={15} /> : <Info size={15} />}
          </span>
          <span className="toast-text">{toast.text}</span>
          <button type="button" aria-label="Dismiss message" onClick={() => dismiss(toast.id)}>
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
