// Instructions: run `npm run test:transport-fetch-binding` from shared/. This
// regression test simulates a WebView fetch implementation that rejects calls
// made with the wrong receiver and verifies the default transport binding.

import {
  SystemDriveAuthenticatedRestTransport,
} from './SystemDrive_AuthenticatedRestTransport_Client';
import type {
  SystemDriveSecureSessionStorage,
  SystemDriveStoredAuthenticatedSession,
} from './SystemDrive_SecureSessionStorage_Contract';

const originalFetch = globalThis.fetch;

const emptyStorage: SystemDriveSecureSessionStorage = {
  async load(): Promise<SystemDriveStoredAuthenticatedSession | undefined> { return undefined; },
  async save(session): Promise<SystemDriveStoredAuthenticatedSession> {
    return {
      access_token: session.access_token,
      refresh_token: session.refresh_token,
      expires_at_epoch_ms: Date.now() + session.expires_in * 1000,
      session: session.session,
    };
  },
  async clear(): Promise<void> {},
};

/** Verifies that the default transport invokes fetch with globalThis as receiver. */
async function runFetchBindingRegressionTest(): Promise<void> {
  globalThis.fetch = function fetchWithWindowReceiver(this: typeof globalThis, input, init) {
    if (this !== globalThis) throw new TypeError('Illegal invocation');
    void input;
    void init;
    return Promise.resolve(new Response(JSON.stringify({ data: { ok: true }, request_id: 'test' }), {
      status: 200,
      headers: { 'content-type': 'application/json' },
    }));
  } as typeof fetch;
  try {
    const transport = new SystemDriveAuthenticatedRestTransport({
      apiBaseUrl: 'http://127.0.0.1:5150',
      secureSessionStorage: emptyStorage,
    });
    const response = await transport.requestPublic<{ ok: boolean }>('/auth/login');
    if (!response.ok) throw new Error('fetch binding regression returned an unexpected response');
  } finally {
    globalThis.fetch = originalFetch;
  }
}

await runFetchBindingRegressionTest();
