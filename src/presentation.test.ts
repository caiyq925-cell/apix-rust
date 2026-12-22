import { describe, expect, it } from 'vitest';
import {
  chipToneForExecution,
  chipToneForHistory,
  chipToneForState,
  toneForHttpStatus,
} from './presentation';
import { newExecutionState } from './workbench';

describe('M0-004 status chip visual classification', () => {
  it('maps HTTP status classes to 05 tones', () => {
    expect(toneForHttpStatus(200)).toBe('success');
    expect(toneForHttpStatus(204)).toBe('success');
    expect(toneForHttpStatus(301)).toBe('info');
    expect(toneForHttpStatus(304)).toBe('info');
    expect(toneForHttpStatus(400)).toBe('warning');
    expect(toneForHttpStatus(404)).toBe('warning');
    expect(toneForHttpStatus(418)).toBe('warning');
    expect(toneForHttpStatus(500)).toBe('danger');
    expect(toneForHttpStatus(503)).toBe('danger');
    expect(toneForHttpStatus(null)).toBe('neutral');
    expect(toneForHttpStatus(101)).toBe('neutral');
  });

  it('classifies history statuses by httpStatus and failure kind', () => {
    expect(chipToneForHistory('success', 200)).toBe('success');
    expect(chipToneForHistory('success', null)).toBe('success');
    expect(chipToneForHistory('httpError', 301)).toBe('info');
    expect(chipToneForHistory('httpError', 400)).toBe('warning');
    expect(chipToneForHistory('httpError', 404)).toBe('warning');
    expect(chipToneForHistory('httpError', 500)).toBe('danger');
    expect(chipToneForHistory('httpError', null)).toBe('danger');
    expect(chipToneForHistory('transportFailed', null)).toBe('danger');
    expect(chipToneForHistory('transportFailed', 200)).toBe('danger');
    expect(chipToneForHistory('cancelled', null)).toBe('neutral');
    expect(chipToneForHistory('cancelled', 200)).toBe('neutral');
  });

  it('classifies live execution phases consistently with history', () => {
    expect(chipToneForExecution('completed', 200)).toBe('success');
    expect(chipToneForExecution('completed', 201)).toBe('success');
    expect(chipToneForExecution('completed', null)).toBe('success');
    expect(chipToneForExecution('completed', 302)).toBe('info');
    expect(chipToneForExecution('completed', 404)).toBe('warning');
    expect(chipToneForExecution('completed', 500)).toBe('danger');
    expect(chipToneForExecution('failed', null)).toBe('danger');
    expect(chipToneForExecution('failed', 200)).toBe('danger');
    expect(chipToneForExecution('cancelled', null)).toBe('neutral');
    expect(chipToneForExecution('starting', null)).toBe('accent');
    expect(chipToneForExecution('running', null)).toBe('accent');
    expect(chipToneForExecution('cancelling', null)).toBe('accent');
  });

  it('keeps live and history tones aligned for the same outcome', () => {
    expect(chipToneForHistory('success', 200)).toBe(chipToneForExecution('completed', 200));
    expect(chipToneForHistory('httpError', 404)).toBe(chipToneForExecution('completed', 404));
    expect(chipToneForHistory('httpError', 500)).toBe(chipToneForExecution('completed', 500));
    expect(chipToneForHistory('transportFailed', null)).toBe(chipToneForExecution('failed', null));
    expect(chipToneForHistory('cancelled', null)).toBe(chipToneForExecution('cancelled', null));
  });

  it('derives a tone from a live execution state including TLS failures', () => {
    const running = newExecutionState(1);
    expect(chipToneForState(running)).toBe('accent');
    const http404 = {
      ...running,
      phase: 'completed' as const,
      httpStatus: 404,
    };
    expect(chipToneForState(http404)).toBe('warning');
    const tlsFailure = {
      ...running,
      phase: 'failed' as const,
      error: {
        code: 'TLS_ERROR',
        message: 'TLS handshake failed',
        retryable: false,
        fieldErrors: [],
        details: null,
      },
    };
    expect(chipToneForState(tlsFailure)).toBe('danger');
  });
});
