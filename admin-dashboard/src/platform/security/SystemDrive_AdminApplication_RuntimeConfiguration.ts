export interface SystemDriveAdminApplicationRuntimeConfiguration {
  apiBaseUrl: string;
  strongholdPassword: string;
}

/** Reads mandatory dashboard runtime settings; missing secrets fail closed. */
export function SystemDrive_readAdminApplicationRuntimeConfiguration(): SystemDriveAdminApplicationRuntimeConfiguration {
  const apiBaseUrl = import.meta.env.VITE_SYSTEM_DRIVE_API_BASE_URL?.trim();
  const strongholdPassword = import.meta.env.VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD?.trim();
  if (!apiBaseUrl || !strongholdPassword) {
    throw new Error('VITE_SYSTEM_DRIVE_API_BASE_URL and VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD are required');
  }
  return { apiBaseUrl, strongholdPassword };
}
