// Active-trip restore, cancellation, direct P2P payment acknowledgement, and trip conversation.
// يجلب الحقيقة الدائمة فقط؛ لا يستبدلها بأحداث WS محلية.

import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type {
  CustomerActiveTripResponseDTO,
  PaymentHandshakeStatusDTO,
  SystemDriveAuthenticatedRestTransport,
} from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';
import { SystemDrive_uploadFileViaSignedIntent } from '../../platform/files/SystemDrive_ClientFileUpload_IntentAdapter';
import { SystemDriveCustomerTripConversationScreen } from '../conversation/SystemDrive_CustomerTripConversation_Screen';

export interface SystemDriveCustomerActiveTripAndPaymentScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  isRealtimeConnected?: boolean;
}

/** Rehydrates durable active-trip truth and submits idempotent customer payment answers with proof via signed intent. */
export function SystemDriveCustomerActiveTripAndPaymentScreen(
  properties: SystemDriveCustomerActiveTripAndPaymentScreenProperties,
) {
  const queryClient = useQueryClient();
  const [paymentNote, setPaymentNote] = useState('');
  const [externalRefId, setExternalRefId] = useState('');
  const [proofFile, setProofFile] = useState<File | undefined>();
  const [uploadingProof, setUploadingProof] = useState(false);
  const activeTrip = useQuery({
    queryKey: ['customer', 'active-trip'],
    queryFn: () => properties.transport.requestAuthenticated<CustomerActiveTripResponseDTO>('/customer/trips/active'),
    retry: false,
  });
  const cancelTrip = useMutation({
    mutationFn: (tripId: string) => properties.transport.requestAuthenticated(`/customer/trips/${tripId}/cancel`, {
      method: 'POST', body: { client_request_id: SystemDrive_createIdempotencyRequestIdentifier() },
    }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['customer', 'active-trip'] }),
  });
  const answerPayment = useMutation({
    mutationFn: async ({ tripId, answer }: { tripId: string; answer: 'yes' | 'no' }) => {
      const settlement = (activeTrip.data as CustomerActiveTripResponseDTO | undefined)?.settlement_method ?? 'cash';
      const needsProof = (settlement === 'onepay' || settlement === 'local_transfer') && answer === 'yes';
      let proofImageRef: string | undefined;
      if (needsProof) {
        if (!proofFile) throw new Error('صورة الإيصال مطلوبة لطرق onepay/local_transfer');
        if (!externalRefId.trim()) throw new Error('رقم المرجع مطلوب');
        setUploadingProof(true);
        try {
          const fileObject = await SystemDrive_uploadFileViaSignedIntent(properties.transport, proofFile, 'payment_proof_image', 'trip', tripId);
          proofImageRef = fileObject.file_ref;
        } finally { setUploadingProof(false); }
      }
      return properties.transport.requestAuthenticated<PaymentHandshakeStatusDTO>(`/customer/trips/${tripId}/payment-answer`, {
        method: 'POST',
        body: {
          answer,
          note: paymentNote || undefined,
          client_request_id: SystemDrive_createIdempotencyRequestIdentifier(),
          external_ref_id: needsProof ? externalRefId.trim() : undefined,
          proof_image_ref: proofImageRef,
        },
      });
    },
  });

  if (activeTrip.isLoading) return <main className="system-drive-page"><p>يتم استعادة الرحلة النشطة…</p></main>;
  if (activeTrip.isError) return <main className="system-drive-page"><p>لا توجد رحلة نشطة حاليًا.</p></main>;
  const trip = activeTrip.data;
  if (!trip) return <main className="system-drive-page"><p>لا توجد رحلة نشطة حاليًا.</p></main>;
  const needsProof = (trip.settlement_method === 'onepay' || trip.settlement_method === 'local_transfer');
  return <main className="system-drive-page">
    <section className="system-drive-panel">
      <h1>رحلتك الحالية</h1>
      <p>الحالة: {trip.trip_state}</p>
      <p>طريقة التسوية: {trip.settlement_method} · التكلفة: {trip.quoted_total_fare} {trip.quoted_currency}</p>
      {trip.driver && <p>السائق: {trip.driver.full_name} · {trip.driver.vehicle_brand} {trip.driver.vehicle_model} · {trip.driver.vehicle_plate_number}</p>}
      {['matching', 'driver_assigned', 'arrived'].includes(trip.trip_state) &&
        <button onClick={() => cancelTrip.mutate(trip.id)} disabled={cancelTrip.isPending}>إلغاء الرحلة</button>}
    </section>
    {trip.trip_state === 'completed' && <section className="system-drive-panel">
      <h2>تأكيد التسوية المباشرة</h2>
      <p>لا تحتفظ المنصة بأي أموال أو عمولة. أكّد فقط حالة الدفع بينك وبين السائق.</p>
      {needsProof && <p role="note">طريقة الدفع {trip.settlement_method} تتطلب رقم مرجع وصورة إيصال عبر intent موقّع.</p>}
      <label>ملاحظة اختيارية<textarea value={paymentNote} onChange={(event) => setPaymentNote(event.target.value)} /></label>
      {needsProof && <>
        <label>رقم المرجع الخارجي<input value={externalRefId} onChange={(e) => setExternalRefId(e.target.value)} placeholder="onepay_ref_..." /></label>
        <label>صورة الإيصال<input type="file" accept="image/*,application/pdf" onChange={(e) => setProofFile(e.target.files?.[0])} /></label>
      </>}
      <div className="system-drive-actions">
        <button onClick={() => answerPayment.mutate({ tripId: trip.id, answer: 'yes' })} disabled={answerPayment.isPending || uploadingProof}>تم الدفع</button>
        <button className="system-drive-danger" onClick={() => answerPayment.mutate({ tripId: trip.id, answer: 'no' })} disabled={answerPayment.isPending || uploadingProof}>لم يتم الدفع</button>
      </div>
      {uploadingProof && <p role="status">جاري رفع الإيصال عبر intent موقّع…</p>}
      {answerPayment.error && <p role="alert">تعذر تسجيل الإجابة: {String((answerPayment.error as Error).message)}</p>}
      {answerPayment.isSuccess && <p role="status">تم تسجيل الإجابة؛ المقدار المجمّع وتأكيد المنصة سيبقيان صفرًا.</p>}
    </section>}
    <SystemDriveCustomerTripConversationScreen transport={properties.transport} tripId={trip.id} isRealtimeConnected={Boolean(properties.isRealtimeConnected)} />
  </main>;
}
