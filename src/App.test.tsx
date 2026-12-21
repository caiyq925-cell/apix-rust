import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import { IPC_CONTRACT_VERSION } from './contract/generated';

vi.mock('./contract/client', () => ({
  desktopClient: { healthCheck: vi.fn() },
}));

const healthCheck = vi.mocked(desktopClient.healthCheck);

describe('M0-001 desktop shell', () => {
  beforeEach(() => {
    healthCheck.mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('uses the typed desktop IPC response and shows a connected state', async () => {
    healthCheck.mockResolvedValue({
      status: 'ready',
      contractVersion: IPC_CONTRACT_VERSION,
      timestamp: '2026-12-21T00:00:00Z',
    });
    render(<App />);
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('已连接'));
    expect(healthCheck).toHaveBeenCalled();
    expect(screen.getByText(`契约版本 ${IPC_CONTRACT_VERSION}`)).toBeTruthy();
  });

  it('does not show a fake response or enabled request actions', async () => {
    healthCheck.mockResolvedValue({
      status: 'ready',
      contractVersion: IPC_CONTRACT_VERSION,
      timestamp: '2026-12-21T00:00:00Z',
    });
    render(<App />);
    expect(screen.getByRole('button', { name: /发送/ }).hasAttribute('disabled')).toBe(true);
    expect(screen.getByRole('button', { name: /保存/ }).hasAttribute('disabled')).toBe(true);
    expect(screen.getByText('尚无响应')).toBeTruthy();
  });

  it('rejects incompatible contract versions instead of claiming connection', async () => {
    healthCheck.mockResolvedValue({
      status: 'ready',
      contractVersion: 'incompatible',
      timestamp: '2026-12-21T00:00:00Z',
    });
    render(<App />);
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('连接失败'));
  });

  it('supports a failing IPC response and an explicit retry', async () => {
    healthCheck.mockRejectedValueOnce(new Error('IPC unavailable')).mockResolvedValueOnce({
      status: 'ready',
      contractVersion: IPC_CONTRACT_VERSION,
      timestamp: '2026-12-21T00:00:00Z',
    });
    render(<App />);
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('连接失败'));
    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('已连接'));
    expect(healthCheck).toHaveBeenCalledTimes(2);
  });

  it('marks browser-only preview as non-desktop and never invokes IPC', async () => {
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    render(<App />);
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('未连接桌面宿主'));
    expect(healthCheck).not.toHaveBeenCalled();
  });

  it('switches language and theme without enabling unsupported actions', async () => {
    healthCheck.mockResolvedValue({
      status: 'ready',
      contractVersion: IPC_CONTRACT_VERSION,
      timestamp: '2026-12-21T00:00:00Z',
    });
    render(<App />);
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByText('Request workbench')).toBeTruthy();
    fireEvent.change(screen.getByLabelText('Theme'), { target: { value: 'light' } });
    expect(document.querySelector('[data-theme="light"]')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Send/ }).hasAttribute('disabled')).toBe(true);
  });
});
