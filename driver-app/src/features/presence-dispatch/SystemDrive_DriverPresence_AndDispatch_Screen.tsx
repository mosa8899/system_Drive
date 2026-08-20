// Driver presence and dispatch feature: authenticated operations only.

import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type {
  DispatchRideRequestEventDTO,
  DriverStatusDTO,
  SystemDriveAuthenticatedRestTransport,
  WsEventEnvelopeDTO,
} from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';

export interface SystemDriveDriverPresenceAndDispatchScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  latestRealtimeEvent?: WsEventEnvelopeDTO;
}

/** Renders server-backed presence controls and time-sensitive offer decisions. */
export function SystemDriveDriverPresenceAndDispatchScreen(
  properties: SystemDriveDriverPresenceAndDispatchScreenProperties,
) {
  const queryClient = useQueryClient();
  const [offer, setOffer] = useState<DispatchRideRequestEventDTO>();
  const status = useQuery({
    queryKey: ['driver', 'status'],
    queryFn: () => properties.transport.requestAuthenticated<DriverStatusDTO>('/driver/status'),
    retry: false,
  });
  const updateStatus = useMutation({
    mutationFn: (nextStatus: 'online_idle' | 'offline') => properties.transport.requestAuthenticated<DriverStatusDTO>('/driver/status', {
      method: 'PATCH', body: { status: nextStatus },
    }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['driver', 'status'] }),
  });
  const decideOffer = useMutation({
    mutationFn: ({ offerId, decision }: { offerId: string; decision: 'accept' | 'decline' }) =>
      properties.transport.requestAuthenticated(`/driver/dispatch-offers/${offerId}/${decision}`, {
        method: 'POST', body: { client_request_id: SystemDrive_createIdempotencyRequestIdentifier() },
      }),
    onSuccess: () => {
      setOffer(undefined);
      void queryClient.invalidateQueries({ queryKey: ['driver', 'active-trip'] });
      void queryClient.invalidateQueries({ queryKey: ['driver', 'status'] });
    },
  });
  useEffect(() => {
    if (properties.latestRealtimeEvent?.type === 'dispatch.ride_request') {
      setOffer(properties.latestRealtimeEvent.payload as DispatchRideRequestEventDTO);
    }
  }, [properties.latestRealtimeEvent]);

  return <section className="system-drive-panel">
    <h2>حالة التوفر</h2>
    <p>{status.data ? `الحالة: ${status.data.driver_state}` : 'سجّل الدخول لقراءة حالة التوفر.'}</p>
    <div className="system-drive-actions">
      <button onClick={() => updateStatus.mutate('online_idle')} disabled={updateStatus.isPending}>متصل ومتاح</button>
      <button className="system-drive-muted" onClick={() => updateStatus.mutate('offline')} disabled={updateStatus.isPending}>غير متصل</button>
    </div>
    {status.error || updateStatus.error ? <p role="alert">الخادم لم يقبل تغيير الحالة.</p> : null}
    {offer && <div aria-live="assertive">
      <h2>عرض رحلة جديد</h2>
      <p>المسافة: {offer.distance_km} كم · الوصول التقريبي: {offer.eta_seconds} ثانية</p>
      <p>معرّف العرض: {offer.offer_id}</p>
      <div className="system-drive-actions">
        <button onClick={() => decideOffer.mutate({ offerId: offer.offer_id, decision: 'accept' })} disabled={decideOffer.isPending}>قبول</button>
        <button className="system-drive-danger" onClick={() => decideOffer.mutate({ offerId: offer.offer_id, decision: 'decline' })} disabled={decideOffer.isPending}>رفض</button>
      </div>
    </div>}
  </section>;
}
