import type {
  ApiError,
  NetworkSettings,
  RequestDraft,
  RequestNetwork,
  RequestNetworkProxyMode,
} from '../../contract/generated';

export const DEFAULT_NETWORK_SETTINGS: NetworkSettings = {
  followRedirects: true,
  maxRedirects: 5,
  preserveMethodOnRedirect: false,
  preserveAuthorizationOnCrossHost: false,
  removeRefererOnRedirect: true,
  retry: {
    maxAttempts: 1,
    backoffMs: '500',
    maxBackoffMs: '30000',
    jitter: true,
    totalDeadlineMs: null,
    allowNonIdempotent: false,
  },
  tls: { insecureSkipVerify: false },
  proxy: { mode: 'none', url: null, noProxy: [] },
  cookieJar: { enabled: true, domainsAllowlist: [] },
};

export function cloneNetworkSettings(settings: NetworkSettings): NetworkSettings {
  return {
    ...settings,
    retry: { ...settings.retry },
    tls: { ...settings.tls },
    proxy: { ...settings.proxy, noProxy: [...settings.proxy.noProxy] },
    cookieJar: {
      ...settings.cookieJar,
      domainsAllowlist: [...settings.cookieJar.domainsAllowlist],
    },
  };
}

export function normalizeSettings(settings: NetworkSettings | null | undefined): NetworkSettings {
  if (settings === null || settings === undefined)
    return cloneNetworkSettings(DEFAULT_NETWORK_SETTINGS);
  return cloneNetworkSettings(settings);
}

function parseSafeInt(raw: string): number | null {
  if (!/^(0|[1-9]\d*)$/.test(raw)) return null;
  const value = Number(raw);
  return Number.isSafeInteger(value) ? value : null;
}

export function isValidHostPattern(raw: string): boolean {
  if (raw.length === 0 || raw.length > 253) return false;
  if (/\s/.test(raw)) return false;
  const host = raw.startsWith('*.') ? raw.slice(2) : raw;
  if (host.length === 0 || host.startsWith('.') || host.endsWith('.') || host.includes('*')) {
    return false;
  }
  return host.split('.').every((label) => /^[A-Za-z0-9_-]{1,63}$/.test(label));
}

export function isValidProxyUrl(raw: string): boolean {
  if (raw.length === 0 || raw.length > 2048) return false;
  let parsed: URL;
  try {
    parsed = new URL(raw);
  } catch {
    return false;
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return false;
  if (parsed.username !== '' || parsed.password !== '') return false;
  return parsed.hostname.length > 0;
}

function fieldError(message: string, field: string): ApiError {
  return {
    code: 'INVALID_INPUT',
    message: 'Network settings validation failed',
    retryable: false,
    fieldErrors: [{ field, message }],
    details: null,
  };
}

export function validateNetworkSettings(settings: NetworkSettings): ApiError | null {
  const fields: { field: string; message: string }[] = [];
  if (
    !Number.isInteger(settings.maxRedirects) ||
    settings.maxRedirects < 0 ||
    settings.maxRedirects > 20
  ) {
    fields.push({
      field: 'settings.maxRedirects',
      message: 'maxRedirects must be between 0 and 20',
    });
  }
  const retry = settings.retry;
  if (!Number.isInteger(retry.maxAttempts) || retry.maxAttempts < 1 || retry.maxAttempts > 10) {
    fields.push({
      field: 'settings.retry.maxAttempts',
      message: 'maxAttempts must be between 1 and 10',
    });
  }
  const backoff = parseSafeInt(retry.backoffMs);
  if (backoff === null || backoff > 60_000) {
    fields.push({ field: 'settings.retry.backoffMs', message: 'backoffMs must not exceed 60000' });
  }
  const maxBackoff = parseSafeInt(retry.maxBackoffMs);
  if (maxBackoff === null || maxBackoff > 300_000) {
    fields.push({
      field: 'settings.retry.maxBackoffMs',
      message: 'maxBackoffMs must not exceed 300000',
    });
  }
  if (retry.totalDeadlineMs !== null) {
    const total = parseSafeInt(retry.totalDeadlineMs);
    if (total === null || total < 1 || total > 300_000) {
      fields.push({
        field: 'settings.retry.totalDeadlineMs',
        message: 'totalDeadlineMs must be between 1 and 300000',
      });
    }
  }
  if (settings.proxy.mode === 'custom') {
    if (settings.proxy.url === null || !isValidProxyUrl(settings.proxy.url)) {
      fields.push({
        field: 'settings.proxy.url',
        message: 'Proxy URL must use http or https',
      });
    }
  } else if (
    settings.proxy.url !== null &&
    settings.proxy.url !== '' &&
    !isValidProxyUrl(settings.proxy.url)
  ) {
    fields.push({ field: 'settings.proxy.url', message: 'Proxy URL must use http or https' });
  }
  if (settings.proxy.noProxy.length > 100) {
    fields.push({
      field: 'settings.proxy.noProxy',
      message: 'noProxy may contain at most 100 entries',
    });
  }
  settings.proxy.noProxy.forEach((entry, index) => {
    if (!isValidHostPattern(entry)) {
      fields.push({
        field: `settings.proxy.noProxy[${index}]`,
        message: 'noProxy entries must be a host or *.suffix',
      });
    }
  });
  if (settings.cookieJar.domainsAllowlist.length > 100) {
    fields.push({
      field: 'settings.cookieJar.domainsAllowlist',
      message: 'domainsAllowlist may contain at most 100 entries',
    });
  }
  settings.cookieJar.domainsAllowlist.forEach((entry, index) => {
    if (!isValidHostPattern(entry)) {
      fields.push({
        field: `settings.cookieJar.domainsAllowlist[${index}]`,
        message: 'Allowlist entries must be a host or *.suffix',
      });
    }
  });
  if (fields.length === 0) return null;
  const error = fieldError(fields[0].message, fields[0].field);
  error.fieldErrors = fields;
  return error;
}

export function validateRequestNetwork(network: RequestNetwork | undefined): ApiError | null {
  if (network === undefined) return null;
  const fields: { field: string; message: string }[] = [];
  if (
    network.maxRedirects !== undefined &&
    (!Number.isInteger(network.maxRedirects) ||
      network.maxRedirects < 0 ||
      network.maxRedirects > 20)
  ) {
    fields.push({
      field: 'network.maxRedirects',
      message: 'maxRedirects must be between 0 and 20',
    });
  }
  if (
    network.retryMaxAttempts !== undefined &&
    (!Number.isInteger(network.retryMaxAttempts) ||
      network.retryMaxAttempts < 1 ||
      network.retryMaxAttempts > 10)
  ) {
    fields.push({
      field: 'network.retryMaxAttempts',
      message: 'maxAttempts must be between 1 and 10',
    });
  }
  if (fields.length === 0) return null;
  const error = fieldError(fields[0].message, fields[0].field);
  error.fieldErrors = fields;
  return error;
}

/** Removes undefined members and collapses an empty override set to undefined. */
export function cleanRequestNetwork(network: RequestNetwork): RequestNetwork | undefined {
  const clean: RequestNetwork = {};
  if (network.followRedirects !== undefined) clean.followRedirects = network.followRedirects;
  if (network.maxRedirects !== undefined) clean.maxRedirects = network.maxRedirects;
  if (network.preserveMethodOnRedirect !== undefined) {
    clean.preserveMethodOnRedirect = network.preserveMethodOnRedirect;
  }
  if (network.preserveAuthorizationOnCrossHost !== undefined) {
    clean.preserveAuthorizationOnCrossHost = network.preserveAuthorizationOnCrossHost;
  }
  if (network.removeRefererOnRedirect !== undefined) {
    clean.removeRefererOnRedirect = network.removeRefererOnRedirect;
  }
  if (network.retryMaxAttempts !== undefined) {
    clean.retryMaxAttempts = network.retryMaxAttempts;
  }
  if (network.retryAllowNonIdempotent !== undefined) {
    clean.retryAllowNonIdempotent = network.retryAllowNonIdempotent;
  }
  if (network.tlsInsecureSkipVerify !== undefined) {
    clean.tlsInsecureSkipVerify = network.tlsInsecureSkipVerify;
  }
  if (network.cookieJarDisabled !== undefined) clean.cookieJarDisabled = network.cookieJarDisabled;
  if (network.proxyMode !== undefined) clean.proxyMode = network.proxyMode;
  return Object.keys(clean).length === 0 ? undefined : clean;
}

export function triStateValue(value: boolean | undefined): string {
  if (value === undefined) return 'inherit';
  return value ? 'true' : 'false';
}

export function parseTriState(value: string): boolean | undefined {
  if (value === 'true') return true;
  if (value === 'false') return false;
  return undefined;
}

export function parseOptionalCount(value: string): number | undefined {
  const trimmed = value.trim();
  if (trimmed === '') return undefined;
  if (!/^\d+$/.test(trimmed)) return undefined;
  const parsed = Number(trimmed);
  return Number.isSafeInteger(parsed) ? parsed : undefined;
}

export function parsePatternList(raw: string): string[] {
  return raw
    .split(/[\n,]/)
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0);
}

export function defaultProxyMode(): RequestNetworkProxyMode {
  return 'inherit';
}

export function applyRequestNetworkOverride(
  draft: RequestDraft,
  next: RequestNetwork | undefined,
): RequestDraft {
  if (next === undefined) {
    const rest = { ...draft };
    delete rest.network;
    return rest;
  }
  return { ...draft, network: next };
}
