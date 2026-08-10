// Admin permissions bitmask — docs/contracts.md §3.
// 15 permissions; super_admin holds the full mask 32767.
//
// permissions_mask is stored in users.permissions_mask (default 0) and is
// only consulted for administrative/semi-administrative roles.

export const VIEW_ANALYTICS = 1;
export const EXPORT_REPORTS = 2;
export const MANAGE_CUSTOMERS = 4;
export const MANAGE_DRIVERS = 8;
export const VERIFY_DRIVERS = 16;
export const MANAGE_SETTINGS = 32;
export const MANAGE_DISPUTES = 64;
export const MANAGE_VEHICLE_TYPES = 128;
export const MANAGE_SUBSCRIPTION_PLANS = 256;
export const MANAGE_EXEMPTIONS = 512;
export const MANAGE_SUBSCRIPTION_DISCOUNTS = 1024;
export const MANAGE_DRIVER_VEHICLE_CHANGES = 2048;
export const MANAGE_PROMOTIONS = 4096;
export const MANAGE_SUPPORT = 8192;
export const MANAGE_EMERGENCIES = 16384;

export const PERMISSION_COUNT = 15;
export const SUPER_ADMIN_FULL_MASK = (1 << PERMISSION_COUNT) - 1; // 32767

export const PERMISSION_BIT_BY_NAME = {
  VIEW_ANALYTICS,
  EXPORT_REPORTS,
  MANAGE_CUSTOMERS,
  MANAGE_DRIVERS,
  VERIFY_DRIVERS,
  MANAGE_SETTINGS,
  MANAGE_DISPUTES,
  MANAGE_VEHICLE_TYPES,
  MANAGE_SUBSCRIPTION_PLANS,
  MANAGE_EXEMPTIONS,
  MANAGE_SUBSCRIPTION_DISCOUNTS,
  MANAGE_DRIVER_VEHICLE_CHANGES,
  MANAGE_PROMOTIONS,
  MANAGE_SUPPORT,
  MANAGE_EMERGENCIES,
} as const;

export type PermissionName = keyof typeof PERMISSION_BIT_BY_NAME;

export const ALL_PERMISSION_NAMES = Object.keys(PERMISSION_BIT_BY_NAME) as PermissionName[];

export function hasPermission(mask: number, bit: number): boolean {
  return (mask & bit) === bit;
}

export function hasAnyPermission(mask: number, bits: number[]): boolean {
  return bits.some((b) => hasPermission(mask, b));
}

export function isSuperAdminMask(mask: number): boolean {
  return mask === SUPER_ADMIN_FULL_MASK;
}
