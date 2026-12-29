import { describe, expect, it } from 'vitest';

import { describeError, toApiError, UNKNOWN_ERROR } from './errors';

describe('toApiError', () => {
  it('keeps a structured Core error intact', () => {
    const mapped = toApiError({
      code: 'UNSUPPORTED_CODEC',
      message: 'This file uses HEVC video.',
      detail: 'Convert it to H.264 MP4 or use a web pack.',
      retryable: false,
    });
    expect(mapped).toEqual({
      code: 'UNSUPPORTED_CODEC',
      message: 'This file uses HEVC video.',
      detail: 'Convert it to H.264 MP4 or use a web pack.',
      retryable: false,
    });
  });

  it('parses a JSON string returned by an invoke rejection', () => {
    const mapped = toApiError(
      JSON.stringify({ code: 'NOT_FOUND', message: 'Wallpaper not found.', detail: null, retryable: false }),
    );
    expect(mapped.code).toBe('NOT_FOUND');
    expect(mapped.message).toBe('Wallpaper not found.');
  });

  it('wraps a plain string rejection', () => {
    expect(toApiError('Display is not connected.')).toEqual({
      ...UNKNOWN_ERROR,
      message: 'Display is not connected.',
      detail: null,
    });
  });

  it('maps an Error instance to a retryable unknown error', () => {
    const mapped = toApiError(new Error('ipc closed'));
    expect(mapped.code).toBe('UNKNOWN');
    expect(mapped.message).toBe('ipc closed');
    expect(mapped.retryable).toBe(true);
  });

  it('never returns an empty message for odd values', () => {
    for (const odd of [null, undefined, 42, {}, { message: '' }, '']) {
      const mapped = toApiError(odd);
      expect(mapped.message.length).toBeGreaterThan(0);
      expect(mapped.code.length).toBeGreaterThan(0);
    }
  });
});

describe('describeError', () => {
  it('joins message and detail into one sentence', () => {
    expect(
      describeError({ code: 'X', message: 'That did not work.', detail: 'Try again.', retryable: true }),
    ).toBe('That did not work. Try again.');
  });

  it('returns only the message when there is no detail', () => {
    expect(describeError({ code: 'X', message: 'That did not work.', retryable: false })).toBe(
      'That did not work.',
    );
  });
});
