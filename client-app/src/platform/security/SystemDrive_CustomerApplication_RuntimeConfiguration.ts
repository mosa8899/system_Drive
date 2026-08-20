// Runtime configuration is explicit so production origins and vault passwords
// are never silently replaced with insecure development defaults.

export interface SystemDriveCustomerApplicationRuntimeConfiguration {
  apiBaseUrl: string;
  strongholdPassword: string;
}

/** Reads the mandatory customer-desktop runtime settings from Vite environment. */
export function SystemDrive_readCustomerApplicationRuntimeConfiguration(): SystemDriveCustomerApplicationRuntimeConfiguration {
  const apiBaseUrl = import.meta.env.VITE_SYSTEM_DRIVE_API_BASE_URL?.trim();
  const strongholdPassword = import.meta.env.VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD?.trim();
  if (!apiBaseUrl || !strongholdPassword) {
    throw new Error('VITE_SYSTEM_DRIVE_API_BASE_URL and VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD are required');
  }
  return { apiBaseUrl, strongholdPassword };
}
