// Driver application composition: secure session, realtime offer delivery, and routes.

import { useEffect, useMemo, useState } from 'react';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';
import { useQueryClient } from '@tanstack/react-query';
import type { AuthTokenPairDTO, SystemDriveStoredAuthenticatedSession, WsEventEnvelopeDTO } from '@system-drive/shared';
import { SystemDriveAuthenticatedRestTransport, SystemDriveRealtimeConnectionManager } from '@system-drive/shared';
import { SystemDriveDriverActiveTripLifecycleAndPaymentScreen } from '../features/active-trip/SystemDrive_DriverActiveTrip_LifecycleAndPayment_Screen';
import { SystemDriveDriverAuthenticationScreen } from '../features/authentication/SystemDrive_DriverAuthentication_Screen';
import { SystemDriveDriverKycProfileAndDocumentsScreen } from '../features/kyc/SystemDrive_DriverKyc_ProfileAndDocuments_Screen';
import { SystemDriveDriverLocationStatusIndicator } from '../features/location/SystemDrive_DriverLocation_StatusIndicator';
import { SystemDriveDriverPresenceAndDispatchScreen } from '../features/presence-dispatch/SystemDrive_DriverPresence_AndDispatch_Screen';
import { SystemDriveDriverSafetyAndSupportScreen } from '../features/safety-support/SystemDrive_DriverSafetyAndSupport_Screen';
import { SystemDriveDriverVehicleChangeRequestScreen } from '../features/vehicle-change/SystemDrive_DriverVehicleChange_RequestScreen';
import { SystemDrive_readDriverApplicationRuntimeConfiguration } from '../platform/security/SystemDrive_DriverApplication_RuntimeConfiguration';
import { SystemDriveTauriStrongholdSecureSessionStorage } from '../platform/security/SystemDrive_TauriStrongholdSecureSession_Storage';
import { SystemDriveTauriWebSocketAdapter } from '../platform/realtime/SystemDrive_TauriWebSocket_Adapter';

/** Restores driver session state then coordinates routes with authenticated realtime hints. */
export function SystemDriveDriverApplicationRoot() {
  const queryClient = useQueryClient();
  const runtime = useMemo(SystemDrive_readDriverApplicationRuntimeConfiguration, []);
  const storage = useMemo(() => new SystemDriveTauriStrongholdSecureSessionStorage(runtime.strongholdPassword), [runtime]);
  const transport = useMemo(() => new SystemDriveAuthenticatedRestTransport({ apiBaseUrl: runtime.apiBaseUrl, secureSessionStorage: storage }), [runtime, storage]);
  const realtime = useMemo(() => new SystemDriveRealtimeConnectionManager(new SystemDriveTauriWebSocketAdapter(), runtime.apiBaseUrl.replace(/^http/, 'ws')), [runtime]);
  const [session, setSession] = useState<SystemDriveStoredAuthenticatedSession>();
  const [latestRealtimeEvent, setLatestRealtimeEvent] = useState<WsEventEnvelopeDTO>();
  const [isRealtimeConnected, setIsRealtimeConnected] = useState(false);
  const [restoring, setRestoring] = useState(true);

  useEffect(() => { storage.load().then(setSession).finally(() => setRestoring(false)); }, [storage]);
  useEffect(() => {
    if (!session) return;
    const unsubscribe = realtime.subscribe((event) => {
      setLatestRealtimeEvent(event);
      void queryClient.invalidateQueries({ queryKey: ['driver'] });
      if (event.type === 'trip.message_created' || event.type === 'trip.conversation_frozen') {
        void queryClient.invalidateQueries({ queryKey: ['driver', 'conversation'] });
      }
      if (event.type === 'trip.status_changed' || event.type === 'trip.cancelled' || event.type.startsWith('payment.') || event.type === 'dispatch.ride_request') {
        void queryClient.invalidateQueries({ queryKey: ['driver', 'active-trip'] });
        void queryClient.invalidateQueries({ queryKey: ['driver', 'status'] });
      }
    });
    void realtime.connect(session.access_token).then(() => setIsRealtimeConnected(true)).catch(() => setIsRealtimeConnected(false));
    return () => { unsubscribe(); void realtime.disconnect().then(() => setIsRealtimeConnected(false)); };
  }, [queryClient, realtime, session]);
  const onAuthenticated = async (tokens: AuthTokenPairDTO) => {
    if (tokens.session.role !== 'driver') throw new Error('حساب سائق مطلوب لهذا التطبيق');
    setSession(await storage.save(tokens));
  };
  if (restoring) return <main className="system-drive-page"><p>يتم فتح الجلسة الآمنة…</p></main>;
  return <HashRouter><Routes>
    <Route path="/operations" element={<main className="system-drive-page"><SystemDriveDriverAuthenticationScreen transport={transport} onAuthenticated={onAuthenticated} /><SystemDriveDriverPresenceAndDispatchScreen transport={transport} latestRealtimeEvent={latestRealtimeEvent} />{session && <SystemDriveDriverLocationStatusIndicator transport={transport} isRealtimeConnected={isRealtimeConnected} />}</main>} />
    <Route path="/trip" element={session ? <SystemDriveDriverActiveTripLifecycleAndPaymentScreen transport={transport} isRealtimeConnected={isRealtimeConnected} /> : <Navigate to="/operations" replace />} />
    <Route path="/kyc" element={session ? <SystemDriveDriverKycProfileAndDocumentsScreen transport={transport} /> : <Navigate to="/operations" replace />} />
    <Route path="/vehicle-change" element={session ? <SystemDriveDriverVehicleChangeRequestScreen transport={transport} /> : <Navigate to="/operations" replace />} />
    <Route path="/support" element={session ? <SystemDriveDriverSafetyAndSupportScreen transport={transport} /> : <Navigate to="/operations" replace />} />
    <Route path="*" element={<Navigate to={session ? '/trip' : '/operations'} replace />} />
  </Routes></HashRouter>;
}
