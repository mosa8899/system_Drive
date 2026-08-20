// Driver desktop runtime configuration; no insecure default origins or vault keys.

export interface SystemDriveDriverApplicationRuntimeConfiguration {
  apiBaseUrl: string;
  strongholdPassword: string;
}

/** Reads mandatory deployment-provided API and Stronghold configuration. */
export function SystemDrive_readDriverApplicationRuntimeConfiguration(): SystemDriveDriverApplicationRuntimeConfiguration {
  const apiBaseUrl = import.meta.env.VITE_SYSTEM_DRIVE_API_BASE_URL?.trim();
  const strongholdPassword = import.meta.env.VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD?.trim();
  if (!apiBaseUrl || !strongholdPassword) {
    throw new Error('VITE_SYSTEM_DRIVE_API_BASE_URL and VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD are required');
  }
  return { apiBaseUrl, strongholdPassword };
}
