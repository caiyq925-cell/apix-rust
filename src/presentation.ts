import type { ExecutionPhase, ExecutionState } from './workbench';

/**
 * Visual tone for status chips. This is a presentation-only classification: it never changes
 * execution/history state, storage, or events (05 §4/§7.7, 06 §4.1).
 *
 * Mapping: 2xx/completed -> success, 3xx -> info, 4xx -> warning, 5xx -> danger,
 * failed (connect/transport/TLS/timeout/storage) -> danger, cancelled -> neutral,
 * starting/running/cancelling -> accent.
 */
export type StatusTone = 'success' | 'info' | 'warning' | 'danger' | 'neutral' | 'accent';

export function toneForHttpStatus(status: number | null): StatusTone {
  if (status === null) return 'neutral';
  if (status >= 500) return 'danger';
  if (status >= 400) return 'warning';
  if (status >= 300) return 'info';
  if (status >= 200) return 'success';
  return 'neutral';
}

export function chipToneForHistory(
  status: 'success' | 'httpError' | 'transportFailed' | 'cancelled',
  httpStatus: number | null,
): StatusTone {
  switch (status) {
    case 'success':
      return httpStatus === null ? 'success' : toneForHttpStatus(httpStatus);
    case 'httpError':
      return httpStatus === null ? 'danger' : toneForHttpStatus(httpStatus);
    case 'transportFailed':
      return 'danger';
    case 'cancelled':
      return 'neutral';
  }
}

export function chipToneForExecution(phase: ExecutionPhase, httpStatus: number | null): StatusTone {
  switch (phase) {
    case 'completed':
      return httpStatus === null ? 'success' : toneForHttpStatus(httpStatus);
    case 'failed':
      return 'danger';
    case 'cancelled':
      return 'neutral';
    case 'starting':
    case 'running':
    case 'cancelling':
      return 'accent';
  }
}

export function chipToneForState(state: ExecutionState): StatusTone {
  return chipToneForExecution(state.phase, state.httpStatus);
}
