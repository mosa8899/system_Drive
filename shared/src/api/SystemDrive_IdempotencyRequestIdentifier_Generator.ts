// Generates opaque client request identifiers for contract-idempotent mutations.

/** Creates a cryptographically random, request-scoped identifier when available. */
export function SystemDrive_createIdempotencyRequestIdentifier(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  const entropy = Math.random().toString(36).slice(2);
  return `request-${Date.now().toString(36)}-${entropy}`;
}
