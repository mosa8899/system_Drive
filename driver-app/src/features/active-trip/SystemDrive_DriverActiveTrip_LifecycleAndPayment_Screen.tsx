// Driver active-trip restoration, lifecycle transitions, and payment confirmation.
// يعيد بناء الحقيقة بعد reconnect عبر driver.getActiveTrip وdriver.getTripConversation؛ لا يعيد بث أحداث فائتة.

import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { DriverActiveTripDTO, PaymentHandshakeStatusDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';
import { SystemDriveDriverTripConversationScreen } from '../conversation/SystemDrive_DriverTripConversation_Screen';

export interface SystemDriveDriverActiveTripLifecycleAndPaymentScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  isRealtimeConnected?: boolean;
}

/** Rehydrates one active driver trip and performs only server-allowed lifecycle actions. */
export function SystemDriveDriverActiveTripLifecycleAndPaymentScreen(
  properties: SystemDriveDriverActiveTripLifecycleAndPaymentScreenProperties,
) {
  const queryClient = useQueryClient();
  const [paymentNote, setPaymentNote] = useState('');
  const activeTrip = useQuery({
    queryKey: ['driver', 'active-trip'],
    queryFn: () => properties.transport.requestAuthenticated<DriverActiveTripDTO>('/driver/trips/active'),
    retry: false,
  });
  const transition = useMutation({
    mutationFn: ({ tripId, action }: { tripId: string; action: 'arrived' | 'start' | 'complete' }) =>
      properties.transport.requestAuthenticated(`/driver/trips/${tripId}/${action}`, {
        method: 'POST', body: { client_request_id: SystemDrive_createIdempotencyRequestIdentifier() },
      }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['driver', 'active-trip'] }),
  });
  const answerPayment = useMutation({
    mutationFn: ({ tripId, answer }: { tripId: string; answer: 'yes' | 'no' }) =>
      properties.transport.requestAuthenticated<PaymentHandshakeStatusDTO>(`/driver/trips/${tripId}/payment-answer`, {
        method: 'POST', body: { answer, note: paymentNote, client_request_id: SystemDrive_createIdempotencyRequestIdentifier() },
      }),
  });

  if (activeTrip.isLoading) return <main className="system-drive-page"><p>يتم استعادة الرحلة النشطة…</p></main>;
  if (activeTrip.isError) return <main className="system-drive-page"><p>لا توجد رحلة نشطة حاليًا.</p></main>;
  const trip = activeTrip.data;
  if (!trip) return <main className="system-drive-page"><p>لا توجد رحلة نشطة حاليًا.</p></main>;
  return <main className="system-drive-page"><section className="system-drive-panel">
    <h1>رحلتك الحالية</h1>
    <p>الحالة: {trip.trip_state}</p>
    <p>القيمة: {trip.quoted_total_fare} {trip.quoted_currency}</p>
    <div className="system-drive-actions">
      {trip.trip_state === 'driver_assigned' && <button onClick={() => transition.mutate({ tripId: trip.trip_id, action: 'arrived' })}>وصلت</button>}
      {trip.trip_state === 'arrived' && <button onClick={() => transition.mutate({ tripId: trip.trip_id, action: 'start' })}>بدء الرحلة</button>}
      {trip.trip_state === 'in_progress' && <button onClick={() => transition.mutate({ tripId: trip.trip_id, action: 'complete' })}>إنهاء الرحلة</button>}
    </div>
    {transition.error && <p role="alert">رفض الخادم الإجراء بسبب حالة الرحلة الحالية.</p>}
  </section>
  {trip.trip_state === 'completed' && <section className="system-drive-panel">
    <h2>تأكيد استلام التسوية المباشرة</h2>
    <label>ملاحظة اختيارية<textarea value={paymentNote} onChange={(event) => setPaymentNote(event.target.value)} /></label>
    <div className="system-drive-actions">
      <button onClick={() => answerPayment.mutate({ tripId: trip.trip_id, answer: 'yes' })}>تم الاستلام</button>
      <button className="system-drive-danger" onClick={() => answerPayment.mutate({ tripId: trip.trip_id, answer: 'no' })}>لم أستلم</button>
    </div>
    {answerPayment.error && <p role="alert">تعذر تسجيل الإجابة.</p>}
  </section>}<SystemDriveDriverTripConversationScreen transport={properties.transport} tripId={trip.trip_id} isRealtimeConnected={Boolean(properties.isRealtimeConnected)} /></main>;
}
