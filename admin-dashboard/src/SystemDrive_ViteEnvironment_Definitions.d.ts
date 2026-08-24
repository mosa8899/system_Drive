interface ImportMetaEnv {
  readonly VITE_SYSTEM_DRIVE_API_BASE_URL?: string;
  readonly VITE_SYSTEM_DRIVE_STRONGHOLD_PASSWORD?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
