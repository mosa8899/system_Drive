import { appDataDir, join } from "@tauri-apps/api/path";
import { Client, Stronghold } from "@tauri-apps/plugin-stronghold";
import type { AdminSession } from "@ride/shared";

const VAULT_FILE_NAME = "admin-session.hold";
const VAULT_PASSWORD = "ride-hailing-admin-dashboard-vault";
const VAULT_CLIENT_NAME = "admin-dashboard";
const SESSION_RECORD_KEY = "ride-hailing.admin.session";

let strongholdContextPromise: Promise<AdminStrongholdContext> | null = null;

interface AdminStrongholdContext {
  stronghold: Stronghold;
  client: Client;
}

export async function readAdminSession(): Promise<AdminSession | null> {
  const { client } = await getStrongholdContext();
  const store = client.getStore();
  const record = await store.get(SESSION_RECORD_KEY);

  if (!record) {
    return null;
  }

  try {
    const decoded = new TextDecoder().decode(asUint8Array(record));
    return JSON.parse(decoded) as AdminSession;
  } catch {
    return null;
  }
}

export async function saveAdminSession(session: AdminSession): Promise<void> {
  const { stronghold, client } = await getStrongholdContext();
  const store = client.getStore();
  const bytes = Array.from(new TextEncoder().encode(JSON.stringify(session)));

  await store.insert(SESSION_RECORD_KEY, bytes);
  await stronghold.save();
}

export async function clearAdminSession(): Promise<void> {
  const { stronghold, client } = await getStrongholdContext();
  const store = client.getStore();
  await store.remove(SESSION_RECORD_KEY);
  await stronghold.save();
}

async function getStrongholdContext(): Promise<AdminStrongholdContext> {
  if (!strongholdContextPromise) {
    strongholdContextPromise = (async () => {
      const vaultPath = await join(await appDataDir(), VAULT_FILE_NAME);
      const stronghold = await Stronghold.load(vaultPath, VAULT_PASSWORD);

      let client: Client;
      try {
        client = await stronghold.loadClient(VAULT_CLIENT_NAME);
      } catch {
        client = await stronghold.createClient(VAULT_CLIENT_NAME);
      }

      return { stronghold, client };
    })();
  }

  return strongholdContextPromise;
}

function asUint8Array(payload: number[] | Uint8Array): Uint8Array {
  return payload instanceof Uint8Array ? payload : new Uint8Array(payload);
}
