// Secure session contract shared by desktop runtime adapters.

import type { AuthSessionDTO, AuthTokenPairDTO } from '../contracts';

export interface SystemDriveStoredAuthenticatedSession {
  access_token: string;
  refresh_token: string;
  expires_at_epoch_ms: number;
  session: AuthSessionDTO;
}

export interface SystemDriveSecureSessionStorage {
  load(): Promise<SystemDriveStoredAuthenticatedSession | undefined>;
  save(tokens: AuthTokenPairDTO): Promise<SystemDriveStoredAuthenticatedSession>;
  clear(): Promise<void>;
}

/** Converts a server token pair into the value persisted by a secure adapter. */
export function SystemDrive_createStoredAuthenticatedSession(
  tokens: AuthTokenPairDTO,
  nowEpochMs = Date.now(),
): SystemDriveStoredAuthenticatedSession {
  return {
    access_token: tokens.access_token,
    refresh_token: tokens.refresh_token,
    expires_at_epoch_ms: nowEpochMs + tokens.expires_in * 1_000,
    session: tokens.session,
  };
}
