import type { ApiErrorEnvelope, LoginRequest, LoginResponse } from "@ride/shared";

const BACKEND_BASE_URL = "http://127.0.0.1:5150/api/v1";

export class BackendAuthError extends Error {
  public readonly status: number;
  public readonly code: string | null;

  constructor(message: string, status: number, code: string | null) {
    super(message);
    this.name = "BackendAuthError";
    this.status = status;
    this.code = code;
  }
}

export async function loginAdmin(credentials: LoginRequest): Promise<LoginResponse> {
  const response = await fetch(`${BACKEND_BASE_URL}/auth/login`, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify(credentials),
  });

  const body = await safeParseJson(response);

  if (!response.ok) {
    const envelope = body as ApiErrorEnvelope | null;
    throw new BackendAuthError(
      envelope?.error.message ?? `Login failed with HTTP ${response.status}.`,
      response.status,
      envelope?.error.code ?? null
    );
  }

  const data = body as { data?: LoginResponse } | null;
  if (!data?.data) {
    throw new BackendAuthError("The backend returned an unexpected login payload.", response.status, null);
  }

  return data.data;
}

async function safeParseJson(response: Response): Promise<unknown | null> {
  try {
    return await response.json();
  } catch {
    return null;
  }
}
