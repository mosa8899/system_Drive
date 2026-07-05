import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import type { AdminSession, LoginRequest, LoginResponse } from "@ride/shared";
import { loginAdmin, BackendAuthError } from "../lib/backendAuthClient";
import { clearAdminSession, readAdminSession, saveAdminSession } from "../lib/adminSessionVault";

type SessionPhase = "bootstrapping" | "signed_out" | "signing_in" | "signed_in";

interface AdminSessionContextValue {
  phase: SessionPhase;
  session: AdminSession | null;
  signIn: (credentials: LoginRequest) => Promise<LoginResponse>;
  signOut: () => Promise<void>;
}

const AdminSessionContext = createContext<AdminSessionContextValue | null>(null);

export function AdminSessionProvider({ children }: { children: ReactNode }) {
  const [phase, setPhase] = useState<SessionPhase>("bootstrapping");
  const [session, setSession] = useState<AdminSession | null>(null);

  useEffect(() => {
    void hydrateSession();
  }, []);

  async function hydrateSession() {
    try {
      const storedSession = await readAdminSession();
      setSession(storedSession);
      setPhase(storedSession ? "signed_in" : "signed_out");
    } catch {
      setSession(null);
      setPhase("signed_out");
    }
  }

  async function signIn(credentials: LoginRequest) {
    setPhase("signing_in");

    try {
      const response = await loginAdmin(credentials);
      const nextSession: AdminSession = {
        access_token: response.access_token,
        refresh_token: response.refresh_token,
        user: response.user,
      };

      await saveAdminSession(nextSession);
      setSession(nextSession);
      setPhase("signed_in");
      return response;
    } catch (error) {
      setSession(null);
      setPhase("signed_out");
      throw error;
    }
  }

  async function signOut() {
    try {
      await clearAdminSession();
    } catch {
      // The local vault might already be gone; the UI still returns to signed out.
    }
    setSession(null);
    setPhase("signed_out");
  }

  return (
    <AdminSessionContext.Provider value={{ phase, session, signIn, signOut }}>
      {children}
    </AdminSessionContext.Provider>
  );
}

export function useAdminSession() {
  const context = useContext(AdminSessionContext);

  if (!context) {
    throw new Error("useAdminSession must be used within AdminSessionProvider.");
  }

  return context;
}

export function isBackendAuthError(error: unknown): error is BackendAuthError {
  return error instanceof BackendAuthError;
}
