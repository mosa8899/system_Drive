// Customer authentication feature: login only.

import { FormEvent, useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import type { AuthTokenPairDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';

export interface SystemDriveCustomerAuthenticationScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  onAuthenticated: (tokens: AuthTokenPairDTO) => Promise<void>;
}

/** Renders login and returns the server-issued token pair to application composition. */
export function SystemDriveCustomerAuthenticationScreen(
  properties: SystemDriveCustomerAuthenticationScreenProperties,
) {
  const [identifier, setIdentifier] = useState('');
  const [password, setPassword] = useState('');
  const login = useMutation({
    mutationFn: () => properties.transport.requestPublic<AuthTokenPairDTO>('/auth/login', {
      method: 'POST', body: { identifier, password },
    }),
    onSuccess: properties.onAuthenticated,
  });
  const submit = (event: FormEvent) => { event.preventDefault(); login.mutate(); };

  return <section className="system-drive-panel">
    <h1>System Drive</h1>
    <p>تسجيل دخول العميل</p>
    <form onSubmit={submit} className="system-drive-form">
      <label>البريد أو الهاتف<input value={identifier} onChange={(event) => setIdentifier(event.target.value)} required /></label>
      <label>كلمة المرور<input type="password" value={password} onChange={(event) => setPassword(event.target.value)} required /></label>
      <button disabled={login.isPending}>دخول</button>
    </form>
    {login.error && <p role="alert">تعذر تسجيل الدخول. راجع البيانات وحاول مرة أخرى.</p>}
  </section>;
}
