import { useCallback, useEffect, useRef, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type {
  CookieView,
  NetworkCertificateKind,
  NetworkCertificateStatus,
  NetworkSettings,
} from '../../contract/generated';
import type { ToastDraft, ToastKey } from '../../toast';
import { toApiError } from '../../workbench';
import {
  cloneNetworkSettings,
  DEFAULT_NETWORK_SETTINGS,
  normalizeSettings,
  validateNetworkSettings,
} from './networkModel';

interface NetworkState {
  saved: NetworkSettings;
  draft: NetworkSettings;
  revision: string | null;
  loaded: boolean;
  loading: boolean;
  saving: boolean;
  dirty: boolean;
  conflict: boolean;
  certificates: NetworkCertificateStatus;
  cookies: CookieView[];
  cookieLoading: boolean;
}

const INITIAL_CERTIFICATES: NetworkCertificateStatus = {
  caConfigured: false,
  clientIdentityConfigured: false,
};

function initialState(): NetworkState {
  return {
    saved: cloneNetworkSettings(DEFAULT_NETWORK_SETTINGS),
    draft: cloneNetworkSettings(DEFAULT_NETWORK_SETTINGS),
    revision: null,
    loaded: false,
    loading: false,
    saving: false,
    dirty: false,
    conflict: false,
    certificates: INITIAL_CERTIFICATES,
    cookies: [],
    cookieLoading: false,
  };
}

export interface NetworkStoreOptions {
  desktopReady: boolean;
  workspaceId: string | null;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
}

export function useNetworkStore({
  desktopReady,
  workspaceId,
  pushToast,
  dismissToastKey,
}: NetworkStoreOptions) {
  const [state, setState] = useState<NetworkState>(initialState);
  const stateRef = useRef(state);
  const loadSeqRef = useRef(0);
  const saveSeqRef = useRef(0);
  const savingRef = useRef(false);
  const lastWorkspaceIdRef = useRef<string | null>(workspaceId);

  const updateState = useCallback((next: NetworkState) => {
    stateRef.current = next;
    setState(next);
  }, []);

  const refreshCookies = useCallback(
    async (announce = false) => {
      if (typeof desktopClient.cookieJarList !== 'function') return;
      try {
        const response = await desktopClient.cookieJarList();
        updateState({ ...stateRef.current, cookies: response.cookies, cookieLoading: false });
        if (announce) {
          pushToast({
            key: 'network',
            tone: 'info',
            message: { kind: 'plain', key: 'networkCookieJarCleared' },
          });
        }
      } catch {
        updateState({ ...stateRef.current, cookieLoading: false });
      }
    },
    [pushToast, updateState],
  );

  const load = useCallback(
    async (announce = false): Promise<boolean> => {
      const seq = ++loadSeqRef.current;
      updateState({ ...stateRef.current, loading: true });
      try {
        const response = await desktopClient.networkLoad();
        if (seq !== loadSeqRef.current) return false;
        updateState({
          ...stateRef.current,
          saved: normalizeSettings(response.settings),
          draft: normalizeSettings(response.settings),
          revision: response.revision,
          certificates: response.certificates,
          loaded: true,
          loading: false,
          saving: false,
          dirty: false,
          conflict: false,
        });
        dismissToastKey('network');
        if (announce) {
          pushToast({
            key: 'network',
            tone: 'success',
            message: { kind: 'plain', key: 'networkReloaded' },
          });
        }
        await refreshCookies(false);
        return true;
      } catch (error) {
        if (seq !== loadSeqRef.current) return false;
        updateState({ ...stateRef.current, loading: false });
        pushToast({
          key: 'network',
          tone: 'error',
          message: { kind: 'api', key: 'networkLoadFailed', error: toApiError(error) },
        });
        return false;
      }
    },
    [dismissToastKey, pushToast, refreshCookies, updateState],
  );

  const ensureLoaded = useCallback(() => {
    if (stateRef.current.loaded || stateRef.current.loading) return;
    void load(false);
  }, [load]);

  const discardDraft = useCallback(() => {
    saveSeqRef.current += 1;
    savingRef.current = false;
    updateState({
      ...stateRef.current,
      draft: cloneNetworkSettings(stateRef.current.saved),
      dirty: false,
      saving: false,
      conflict: false,
    });
  }, [updateState]);

  const updateDraft = useCallback(
    (updater: (current: NetworkSettings) => NetworkSettings) => {
      const next = updater(cloneNetworkSettings(stateRef.current.draft));
      updateState({ ...stateRef.current, draft: next, dirty: true });
      dismissToastKey('network');
    },
    [dismissToastKey, updateState],
  );

  const save = useCallback(async (): Promise<boolean> => {
    if (!desktopReady || savingRef.current) return false;
    const current = stateRef.current;
    const validation = validateNetworkSettings(current.draft);
    if (validation !== null) {
      pushToast({ key: 'network', tone: 'error', message: { kind: 'fields', error: validation } });
      return false;
    }
    const saveSeq = ++saveSeqRef.current;
    savingRef.current = true;
    updateState({ ...current, saving: true });
    dismissToastKey('network');
    try {
      const response = await desktopClient.networkUpdate({
        settings: cloneNetworkSettings(current.draft),
        baseRevision: current.revision,
      });
      if (saveSeqRef.current !== saveSeq) return false;
      updateState({
        ...stateRef.current,
        saved: normalizeSettings(response.settings),
        draft: normalizeSettings(response.settings),
        revision: response.revision,
        certificates: response.certificates,
        dirty: false,
        saving: false,
        conflict: false,
      });
      pushToast({
        key: 'network',
        tone: 'success',
        message: { kind: 'plain', key: 'networkSavedSuccess' },
      });
      return true;
    } catch (error) {
      if (saveSeqRef.current !== saveSeq) return false;
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') {
        updateState({ ...stateRef.current, saving: false, conflict: true });
        pushToast({
          key: 'network',
          tone: 'error',
          message: { kind: 'plain', key: 'networkSaveConflict' },
        });
      } else if (apiError.fieldErrors.length > 0) {
        updateState({ ...stateRef.current, saving: false });
        pushToast({ key: 'network', tone: 'error', message: { kind: 'fields', error: apiError } });
      } else {
        updateState({ ...stateRef.current, saving: false });
        pushToast({
          key: 'network',
          tone: 'error',
          message: { kind: 'api', key: 'networkSaveFailed', error: apiError },
        });
      }
      return false;
    } finally {
      if (saveSeqRef.current === saveSeq) {
        savingRef.current = false;
        if (stateRef.current.saving) updateState({ ...stateRef.current, saving: false });
      }
    }
  }, [desktopReady, dismissToastKey, pushToast, updateState]);

  const revert = useCallback(() => {
    if (savingRef.current) return;
    updateState({
      ...stateRef.current,
      draft: cloneNetworkSettings(stateRef.current.saved),
      dirty: false,
      conflict: false,
    });
    dismissToastKey('network');
  }, [dismissToastKey, updateState]);

  const reload = useCallback(() => {
    if (savingRef.current) return;
    void load(true);
  }, [load]);

  const setCertificate = useCallback(
    async (kind: NetworkCertificateKind, pem: string): Promise<boolean> => {
      try {
        const status = await desktopClient.networkCertificateSet({ kind, pem });
        updateState({ ...stateRef.current, certificates: status });
        pushToast({
          key: 'network',
          tone: 'success',
          message: { kind: 'plain', key: 'networkTlsSetSuccess' },
        });
        return true;
      } catch (error) {
        const apiError = toApiError(error);
        if (apiError.fieldErrors.length > 0) {
          pushToast({
            key: 'network',
            tone: 'error',
            message: { kind: 'fields', error: apiError },
          });
        } else {
          pushToast({
            key: 'network',
            tone: 'error',
            message: { kind: 'api', key: 'networkTlsSetFailed', error: apiError },
          });
        }
        return false;
      }
    },
    [pushToast, updateState],
  );

  const clearCertificate = useCallback(
    async (kind: NetworkCertificateKind): Promise<void> => {
      try {
        const status = await desktopClient.networkCertificateClear({ kind });
        updateState({ ...stateRef.current, certificates: status });
        pushToast({
          key: 'network',
          tone: 'success',
          message: { kind: 'plain', key: 'networkTlsClearSuccess' },
        });
      } catch (error) {
        pushToast({
          key: 'network',
          tone: 'error',
          message: { kind: 'api', key: 'networkTlsSetFailed', error: toApiError(error) },
        });
      }
    },
    [pushToast, updateState],
  );

  const clearCookies = useCallback(
    async (domain: string | null): Promise<void> => {
      try {
        const response = await desktopClient.cookieJarClear({ domain });
        updateState({ ...stateRef.current, cookies: response.cookies });
        pushToast({
          key: 'network',
          tone: 'success',
          message: { kind: 'plain', key: 'networkCookieJarCleared' },
        });
      } catch (error) {
        pushToast({
          key: 'network',
          tone: 'error',
          message: { kind: 'api', key: 'networkSaveFailed', error: toApiError(error) },
        });
      }
    },
    [pushToast, updateState],
  );

  const refreshCookieList = useCallback(() => {
    void refreshCookies(false);
  }, [refreshCookies]);

  useEffect(() => {
    if (
      workspaceId !== null &&
      lastWorkspaceIdRef.current !== null &&
      lastWorkspaceIdRef.current !== workspaceId
    ) {
      updateState({
        ...initialState(),
        saved: cloneNetworkSettings(stateRef.current.saved),
        draft: cloneNetworkSettings(stateRef.current.saved),
      });
    }
    lastWorkspaceIdRef.current = workspaceId;
  }, [updateState, workspaceId]);

  return {
    loading: state.loading,
    saving: state.saving,
    dirty: state.dirty,
    conflict: state.conflict,
    loaded: state.loaded,
    settings: state.draft,
    savedSettings: state.saved,
    certificates: state.certificates,
    cookies: state.cookies,
    cookieLoading: state.cookieLoading,
    load,
    ensureLoaded,
    refreshCookies,
    updateDraft,
    save,
    revert,
    reload,
    discardDraft,
    setCertificate,
    clearCertificate,
    clearCookies,
    refreshCookieList,
  };
}

export type NetworkStore = ReturnType<typeof useNetworkStore>;
