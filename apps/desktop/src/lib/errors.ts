// Error mapping for typed invoke failures.
// Core returns { code, message, detail, retryable }. Anything else is wrapped
// so the UI never shows "[object Object]" to a person.

export interface ApiError {
  code: string;
  message: string;
  detail: string | null;
  retryable: boolean;
}

export const UNKNOWN_ERROR: ApiError = {
  code: 'UNKNOWN',
  message: 'Something went wrong.',
  detail: 'Try again. If it keeps failing, open the logs.',
  retryable: true,
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

export function toApiError(error: unknown): ApiError {
  if (typeof error === 'string') {
    const trimmed = error.trim();
    if (trimmed.startsWith('{')) {
      try {
        return toApiError(JSON.parse(trimmed));
      } catch {
        // fall through to plain string handling
      }
    }
    return trimmed ? { ...UNKNOWN_ERROR, message: trimmed, detail: null } : UNKNOWN_ERROR;
  }
  if (isRecord(error)) {
    const code = typeof error.code === 'string' && error.code ? error.code : UNKNOWN_ERROR.code;
    const message =
      typeof error.message === 'string' && error.message ? error.message : UNKNOWN_ERROR.message;
    const detail = typeof error.detail === 'string' ? error.detail : null;
    const retryable = typeof error.retryable === 'boolean' ? error.retryable : UNKNOWN_ERROR.retryable;
    return { code, message, detail, retryable };
  }
  if (error instanceof Error && error.message) {
    return { ...UNKNOWN_ERROR, message: error.message, detail: null };
  }
  return UNKNOWN_ERROR;
}

/** One plain sentence for a toast or inline notice. */
export function describeError(error: unknown): string {
  const api = toApiError(error);
  return api.detail ? `${api.message} ${api.detail}` : api.message;
}
