import { appLocalDataDir, join } from '@tauri-apps/api/path';
import { Stronghold } from '@tauri-apps/plugin-stronghold';
import type {
  AuthTokenPairDTO,
  SystemDriveSecureSessionStorage,
  SystemDriveStoredAuthenticatedSession,
} from '@system-drive/shared';
import { SystemDrive_createStoredAuthenticatedSession } from '@system-drive/shared';

const SESSION_KEY = 'authenticated_admin_session';

/** Persists administrator access and refresh tokens in a Tauri Stronghold vault. */
export class SystemDriveAdminStrongholdSecureSessionStorage implements SystemDriveSecureSessionStorage {
  public constructor(private readonly vaultPassword: string) {}

  public async load(): Promise<SystemDriveStoredAuthenticatedSession | undefined> {
    const store = await this.openStore();
    const record = await store.get(SESSION_KEY);
    if (!record) return undefined;
    return JSON.parse(new TextDecoder().decode(new Uint8Array(record))) as SystemDriveStoredAuthenticatedSession;
  }

  public async save(tokens: AuthTokenPairDTO): Promise<SystemDriveStoredAuthenticatedSession> {
    const session = SystemDrive_createStoredAuthenticatedSession(tokens);
    const { stronghold, store } = await this.openVaultAndStore();
    await store.insert(SESSION_KEY, [...new TextEncoder().encode(JSON.stringify(session))]);
    await stronghold.save();
    return session;
  }

  public async clear(): Promise<void> {
    const { stronghold, store } = await this.openVaultAndStore();
    await store.remove(SESSION_KEY);
    await stronghold.save();
  }

  private async openStore() {
    const { store } = await this.openVaultAndStore();
    return store;
  }

  private async openVaultAndStore() {
    const vaultPath = await join(await appLocalDataDir(), 'system_drive_admin_session.hold');
    const stronghold = await Stronghold.load(vaultPath, this.vaultPassword);
    let client;
    try {
      client = await stronghold.loadClient('system_drive_admin_session_client');
    } catch {
      client = await stronghold.createClient('system_drive_admin_session_client');
    }
    return { stronghold, store: client.getStore() };
  }
}
