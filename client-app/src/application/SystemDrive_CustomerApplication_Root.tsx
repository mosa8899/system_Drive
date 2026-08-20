// Customer application composition: secure session, router, REST truth, and realtime hints.

import { useEffect, useMemo, useState } from 'react';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';
import { useQueryClient } from '@tanstack/react-query';
import type { AuthTokenPairDTO, SystemDriveStoredAuthenticatedSession } from '@system-drive/shared';
import {
  SystemDriveAuthenticatedRestTransport,
  SystemDriveRealtimeConnectionManager,
} from '@system-drive/shared';
import { SystemDriveCustomerActiveTripAndPaymentScreen } from '../features/active-trip/SystemDrive_CustomerActiveTrip_AndPayment_Screen';
import { SystemDriveCustomerAuthenticationScreen } from '../features/authentication/SystemDrive_CustomerAuthentication_Screen';
import { SystemDriveCustomerBookingScreen } from '../features/booking/SystemDrive_CustomerBooking_Screen';
import { SystemDriveCustomerSafetyRatingAndSupportScreen } from '../features/safety-support/SystemDrive_CustomerSafetyRatingAndSupport_Screen';
import { SystemDrive_readCustomerApplicationRuntimeConfiguration } from '../platform/security/SystemDrive_CustomerApplication_RuntimeConfiguration';
import { SystemDriveTauriStrongholdSecureSessionStorage } from '../platform/security/SystemDrive_TauriStrongholdSecureSession_Storage';
import { SystemDriveTauriWebSocketAdapter } from '../platform/realtime/SystemDrive_TauriWebSocket_Adapter';

/** Restores the customer session, then composes route screens over the typed transport. */
export function SystemDriveCustomerApplicationRoot() {
  const queryClient = useQueryClient();
  const runtime = useMemo(SystemDrive_readCustomerApplicationRuntimeConfiguration, []);
  const storage = useMemo(() => new SystemDriveTauriStrongholdSecureSessionStorage(runtime.strongholdPassword), [runtime]);
  const transport = useMemo(() => new SystemDriveAuthenticatedRestTransport({
    apiBaseUrl: runtime.apiBaseUrl, secureSessionStorage: storage,
  }), [runtime, storage]);
  const realtime = useMemo(() => new SystemDriveRealtimeConnectionManager(
    new SystemDriveTauriWebSocketAdapter(), runtime.apiBaseUrl.replace(/^http/, 'ws'),
  ), [runtime]);
  const [session, setSession] = useState<SystemDriveStoredAuthenticatedSession>();
  const [restoring, setRestoring] = useState(true);
  const [isRealtimeConnected, setIsRealtimeConnected] = useState(false);

  useEffect(() => {
    storage.load().then(setSession).finally(() => setRestoring(false));
  }, [storage]);
  useEffect(() => {
    if (!session) return;
    const unsubscribe = realtime.subscribe((event) => {
      void queryClient.invalidateQueries({ queryKey: ['customer', 'active-trip'] });
      if (event.type === 'trip.message_created' || event.type === 'trip.conversation_frozen' || event.type === 'trip.message_delivered') {
        void queryClient.invalidateQueries({ queryKey: ['customer', 'conversation'] });
      }
      if (event.type === 'trip.status_changed' || event.type === 'trip.cancelled' || event.type.startsWith('payment.')) {
        void queryClient.invalidateQueries({ queryKey: ['customer', 'active-trip'] });
      }
    });
    void realtime.connect(session.access_token).then(() => setIsRealtimeConnected(true)).catch(() => setIsRealtimeConnected(false));
    return () => { unsubscribe(); void realtime.disconnect().then(() => setIsRealtimeConnected(false)); };
  }, [queryClient, realtime, session]);

  const onAuthenticated = async (tokens: AuthTokenPairDTO) => {
    if (tokens.session.role !== 'customer') throw new Error('حساب العميل مطلوب لهذا التطبيق');
    setSession(await storage.save(tokens));
  };
  if (restoring) return <main className="system-drive-page"><p>يتم فتح الجلسة الآمنة…</p></main>;
  return <HashRouter><Routes>
    <Route path="/booking" element={<main className="system-drive-page"><SystemDriveCustomerAuthenticationScreen transport={transport} onAuthenticated={onAuthenticated} /><SystemDriveCustomerBookingScreen transport={transport} onTripCreated={() => { void queryClient.invalidateQueries({ queryKey: ['customer', 'active-trip'] }); }} /></main>} />
    <Route path="/trip" element={session ? <SystemDriveCustomerActiveTripAndPaymentScreen transport={transport} isRealtimeConnected={isRealtimeConnected} /> : <Navigate to="/booking" replace />} />
    <Route path="/support" element={session ? <SystemDriveCustomerSafetyRatingAndSupportScreen transport={transport} /> : <Navigate to="/booking" replace />} />
    <Route path="*" element={<Navigate to={session ? '/trip' : '/booking'} replace />} />
  </Routes></HashRouter>;
}
