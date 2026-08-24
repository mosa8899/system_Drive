import { useState } from 'react';
import type { AuthLoginRequestDTO, AuthTokenPairDTO } from '@system-drive/shared';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';

interface SystemDriveAdminAuthenticationLoginScreenProps {
  transport: SystemDriveAuthenticatedRestTransport;
  onAuthenticated: (tokens: AuthTokenPairDTO) => Promise<void>;
}

/** Authenticates administrators and rejects non-administrative roles at the UI boundary. */
export function SystemDriveAdminAuthenticationLoginScreen({
  transport,
  onAuthenticated,
}: SystemDriveAdminAuthenticationLoginScreenProps) {
  const [identifier, setIdentifier] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string>();
  const [isSubmitting, setIsSubmitting] = useState(false);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(undefined);
    setIsSubmitting(true);
    try {
      const body: AuthLoginRequestDTO = { identifier: identifier.trim(), password };
      const tokens = await transport.requestPublic<AuthTokenPairDTO, AuthLoginRequestDTO>('/auth/login', { method: 'POST', body });
      const administrativeRoles = ['admin', 'super_admin', 'analyst', 'support_agent', 'fleet_operator'];
      if (!administrativeRoles.includes(tokens.session.role)) throw new Error('هذا الحساب ليس حساباً إدارياً');
      await onAuthenticated(tokens);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'تعذر تسجيل الدخول');
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <main className="admin-auth-page">
      <section className="admin-auth-card">
        <span className="admin-eyebrow">SYSTEM DRIVE / ADMIN</span>
        <h1>الدخول إلى مركز التشغيل</h1>
        <p className="admin-muted">تُحفظ الجلسة داخل Stronghold ولا تُستخدم مساحة التخزين المحلية للمتصفح.</p>
        <form className="admin-form" onSubmit={submit}>
          <label>البريد أو الهاتف<input value={identifier} onChange={(event) => setIdentifier(event.target.value)} autoComplete="username" required /></label>
          <label>كلمة المرور<input value={password} onChange={(event) => setPassword(event.target.value)} type="password" autoComplete="current-password" required /></label>
          {error && <p className="admin-error" role="alert">{error}</p>}
          <button type="submit" disabled={isSubmitting}>{isSubmitting ? 'جارِ التحقق…' : 'دخول آمن'}</button>
        </form>
      </section>
    </main>
  );
}
