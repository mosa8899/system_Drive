// Typed REST transport with secure, single-flight JWT refresh handling.

import type {
  ApiErrorEnvelopeDTO,
  ApiSuccessEnvelopeDTO,
  AuthRefreshRequestDTO,
  AuthTokenPairDTO,
} from '../contracts';
import {
  SystemDriveSecureSessionStorage,
  SystemDriveStoredAuthenticatedSession,
} from './SystemDrive_SecureSessionStorage_Contract';

export class SystemDriveApiTransportError extends Error {
  public readonly status: number;
  public readonly payload?: ApiErrorEnvelopeDTO;

  public constructor(status: number, payload?: ApiErrorEnvelopeDTO) {
    super(payload?.message ?? `System Drive API request failed with HTTP ${status}`);
    this.name = 'SystemDriveApiTransportError';
    this.status = status;
    this.payload = payload;
  }
}

export interface SystemDriveAuthenticatedRestTransportOptions {
  apiBaseUrl: string;
  secureSessionStorage: SystemDriveSecureSessionStorage;
  fetchImplementation?: typeof fetch;
}

type SystemDriveApiRequestInit<TBody> = Omit<RequestInit, 'body'> & { body?: TBody };

/** Owns authenticated REST calls and retries a request once after JWT refresh. */
export class SystemDriveAuthenticatedRestTransport {
  private readonly apiBaseUrl: string;
  private readonly secureSessionStorage: SystemDriveSecureSessionStorage;
  private readonly fetchImplementation: typeof fetch;
  private refreshInFlight?: Promise<SystemDriveStoredAuthenticatedSession>;

  public constructor(options: SystemDriveAuthenticatedRestTransportOptions) {
    this.apiBaseUrl = options.apiBaseUrl.replace(/\/$/, '');
    this.secureSessionStorage = options.secureSessionStorage;
    // Tauri WebViews may enforce Window as fetch's receiver. Binding the
    // default global keeps the transport safe when it calls the injected
    // function through a class property; test adapters remain injectable.
    this.fetchImplementation = options.fetchImplementation ?? globalThis.fetch.bind(globalThis);
  }

  /** Executes a non-authenticated API request and unwraps the canonical envelope. */
  public async requestPublic<TResponse, TBody = unknown>(
    path: string,
    init: SystemDriveApiRequestInit<TBody> = {},
  ): Promise<TResponse> {
    return this.execute<TResponse, TBody>(path, init, undefined);
  }

  /** Executes an authenticated API request, refreshing once only on HTTP 401. */
  public async requestAuthenticated<TResponse, TBody = unknown>(
    path: string,
    init: SystemDriveApiRequestInit<TBody> = {},
  ): Promise<TResponse> {
    const stored = await this.requireSession();
    try {
      return await this.execute<TResponse, TBody>(path, init, stored.access_token);
    } catch (error) {
      if (!(error instanceof SystemDriveApiTransportError) || error.status !== 401) {
        throw error;
      }
      const refreshed = await this.refreshSession(stored.refresh_token);
      return this.execute<TResponse, TBody>(path, init, refreshed.access_token);
    }
  }

  /** Clears the local secure session after a successful best-effort logout. */
  public async logout(): Promise<void> {
    const stored = await this.secureSessionStorage.load();
    if (stored) {
      try {
        await this.execute('/auth/logout', {
          method: 'POST',
          body: { refresh_token: stored.refresh_token },
        }, stored.access_token);
      } catch {
        // Token revocation may already have happened server-side; local cleanup wins.
      }
    }
    await this.secureSessionStorage.clear();
  }

  private async requireSession(): Promise<SystemDriveStoredAuthenticatedSession> {
    const stored = await this.secureSessionStorage.load();
    if (!stored) {
      throw new SystemDriveApiTransportError(401);
    }
    return stored;
  }

  private async refreshSession(refreshToken: string): Promise<SystemDriveStoredAuthenticatedSession> {
    this.refreshInFlight ??= this.execute<AuthTokenPairDTO, AuthRefreshRequestDTO>(
      '/auth/refresh',
      { method: 'POST', body: { refresh_token: refreshToken } },
      undefined,
    ).then((tokens) => this.secureSessionStorage.save(tokens)).finally(() => {
      this.refreshInFlight = undefined;
    });
    try {
      return await this.refreshInFlight;
    } catch (error) {
      await this.secureSessionStorage.clear();
      throw error;
    }
  }

  private async execute<TResponse, TBody>(
    path: string,
    init: SystemDriveApiRequestInit<TBody>,
    accessToken: string | undefined,
  ): Promise<TResponse> {
    const headers = new Headers(init.headers);
    headers.set('accept', 'application/json');
    if (accessToken) headers.set('authorization', `Bearer ${accessToken}`);
    let body: BodyInit | undefined;
    if (init.body !== undefined) {
      headers.set('content-type', 'application/json');
      body = JSON.stringify(init.body);
    }
    const response = await this.fetchImplementation(`${this.apiBaseUrl}/api/v1${path}`, {
      ...init,
      headers,
      body,
    });
    const payload = await response.json().catch(() => undefined) as
      | ApiSuccessEnvelopeDTO<TResponse>
      | { error: ApiErrorEnvelopeDTO }
      | undefined;
    if (!response.ok) {
      throw new SystemDriveApiTransportError(
        response.status,
        payload && 'error' in payload ? payload.error : undefined,
      );
    }
    if (!payload || !('data' in payload)) {
      throw new SystemDriveApiTransportError(response.status);
    }
    return payload.data;
  }
}
