export const APP_ROLES = [
  "customer",
  "driver",
  "analyst",
  "support_agent",
  "fleet_operator",
  "admin",
  "super_admin",
] as const;

export type AppRole = (typeof APP_ROLES)[number];

export const GENDERS = ["male", "female"] as const;
export type Gender = (typeof GENDERS)[number];

export const API_ERROR_CODES = [
  "ERR_VALIDATION_FAILED",
  "ERR_AUTH_INVALID_CREDENTIALS",
  "ERR_AUTH_RATE_LIMITED",
  "ERR_TOKEN_INVALID",
  "ERR_TOKEN_EXPIRED",
  "ERR_TOKEN_REVOKED",
  "ERR_USER_DISABLED",
  "ERR_INSUFFICIENT_PERMISSIONS",
] as const;

export type ApiErrorCode = (typeof API_ERROR_CODES)[number];

export interface ApiEnvelope<T> {
  data: T;
}

export interface ApiPage {
  cursor: string | null;
  next_cursor: string | null;
  limit: number;
  total_estimate: number;
}

export interface PaginatedEnvelope<T> {
  data: T[];
  page: ApiPage;
}

export interface ApiErrorShape {
  code: ApiErrorCode | string;
  message: string;
  fields: Record<string, string[]>;
  retryable: boolean;
  request_id: string;
}

export interface ApiErrorEnvelope {
  error: ApiErrorShape;
}

