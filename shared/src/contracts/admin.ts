import type { AuthUser } from "./auth.js";
import type { AppRole } from "./common.js";

export const ADMIN_ROUTES = ["/login", "/overview"] as const;

export type AdminRoute = (typeof ADMIN_ROUTES)[number];

export interface AdminSession {
  user: AuthUser;
  access_token: string;
  refresh_token: string;
}

export interface AdminOverviewCard {
  key: string;
  label: string;
  value: string;
  tone: "neutral" | "positive" | "warning";
}

export interface AdminLoginState {
  status: "idle" | "loading" | "error" | "authenticated";
  error: string | null;
}

export interface RoleGate {
  role: AppRole;
  canAccessDashboard: boolean;
}

