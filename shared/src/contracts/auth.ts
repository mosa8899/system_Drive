import type { AppRole, Gender } from "./common.js";

export interface AuthUser {
  id: string;
  email: string;
  full_name: string | null;
  phone: string | null;
  role: AppRole;
  gender: Gender;
  is_active: boolean;
  token_version: number;
  created_at: string;
  updated_at: string;
}

export interface JwtClaims {
  sub: string;
  role: AppRole;
  gender: Gender;
  token_version: number;
  iat: number;
  exp: number;
}

export interface LoginRequest {
  email: string;
  password: string;
}

export interface LoginResponse {
  access_token: string;
  refresh_token: string;
  token_type: "Bearer";
  expires_in: number;
  user: AuthUser;
}

export interface RefreshRequest {
  refresh_token: string;
}

export interface RefreshResponse {
  access_token: string;
  token_type: "Bearer";
  expires_in: number;
}

export interface LogoutRequest {
  refresh_token: string;
}

export interface SuperAdminSeedProfile {
  email: string;
  password: string;
  gender: Gender;
  full_name: string;
  role: "super_admin";
}

export const AUTH_STORAGE_KEY = "ride-hailing.admin.jwt";

