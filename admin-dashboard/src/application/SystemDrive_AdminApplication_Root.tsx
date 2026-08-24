import { useEffect, useMemo, useState } from 'react';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';
import { useQueryClient } from '@tanstack/react-query';
import type { AuthTokenPairDTO, SystemDriveStoredAuthenticatedSession } from '@system-drive/shared';
import { SystemDriveAuthenticatedRestTransport, SystemDriveRealtimeConnectionManager } from '@system-drive/shared';
import { SystemDriveAdminAuthenticationLoginScreen } from '../features/authentication/SystemDrive_AdminAuthentication_LoginScreen';
import { SystemDriveAdminOperationalOverviewScreen } from '../features/overview/SystemDrive_AdminOperationalOverview_Screen';
import { SystemDrive_readAdminApplicationRuntimeConfiguration } from '../platform/security/SystemDrive_AdminApplication_RuntimeConfiguration';
import { SystemDriveAdminStrongholdSecureSessionStorage } from '../platform/security/SystemDrive_AdminStrongholdSecureSession_Storage';
import { SystemDriveAdminTauriWebSocketAdapter } from '../platform/realtime/SystemDrive_AdminTauriWebSocket_Adapter';

/** Restores the secure admin session and invalidates dashboard queries on monitor hints. */
export function SystemDriveAdminApplicationRoot() {
  const queryClient = useQueryClient();
  const runtime = useMemo(SystemDrive_readAdminApplicationRuntimeConfiguration, []);
  const storage = useMemo(() => new SystemDriveAdminStrongholdSecureSessionStorage(runtime.strongholdPassword), [runtime]);
  const transport = useMemo(() => new SystemDriveAuthenticatedRestTransport({ apiBaseUrl: runtime.apiBaseUrl, secureSessionStorage: storage }), [runtime, storage]);
  const realtime = useMemo(() => new SystemDriveRealtimeConnectionManager(new SystemDriveAdminTauriWebSocketAdapter(), runtime.apiBaseUrl.replace(/^http/, 'ws')), [runtime]);
  const [session, setSession] = useState<SystemDriveStoredAuthenticatedSession>();
  const [restoring, setRestoring] = useState(true);

  useEffect(() => {
    storage.load().then((stored) => {
      if (stored && ['admin', 'super_admin', 'analyst', 'support_agent', 'fleet_operator'].includes(stored.session.role)) setSession(stored);
    }).finally(() => setRestoring(false));
  }, [storage]);

  useEffect(() => {
    if (!session) return;
    const unsubscribe = realtime.subscribe((event) => {
      if (event.type.startsWith('monitor.') || event.type === 'settings.changed') {
        void queryClient.invalidateQueries({ queryKey: ['admin'] });
      }
    });
    void realtime.connect(session.access_token).catch(() => undefined);
    return () => { unsubscribe(); void realtime.disconnect(); };
  }, [queryClient, realtime, session]);

  const onAuthenticated = async (tokens: AuthTokenPairDTO) => setSession(await storage.save(tokens));
  const onLogout = async () => { await transport.logout(); setSession(undefined); };

  if (restoring) return <main className="admin-auth-page"><p>يتم فتح الجلسة الآمنة…</p></main>;
  return <HashRouter><Routes>
    <Route path="/login" element={session ? <Navigate to="/overview" replace /> : <SystemDriveAdminAuthenticationLoginScreen transport={transport} onAuthenticated={onAuthenticated} />} />
    <Route path="/overview" element={session ? <SystemDriveAdminOperationalOverviewScreen transport={transport} permissionsMask={session.session.permissions_mask} onLogout={onLogout} /> : <Navigate to="/login" replace />} />
    <Route path="*" element={<Navigate to={session ? '/overview' : '/login'} replace />} />
  </Routes></HashRouter>;
}
