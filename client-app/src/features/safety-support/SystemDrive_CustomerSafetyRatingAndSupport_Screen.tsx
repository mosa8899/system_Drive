// Customer safety, trip rating, and owner-only support entry points.

import { FormEvent, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type {
  CustomerActiveTripResponseDTO,
  CustomerTripRatingCreateRequestDTO,
  PagedListResponseDTO,
  SupportTicketDTO,
  SystemDriveAuthenticatedRestTransport,
  TripDTO,
} from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';

export interface SystemDriveCustomerSafetyRatingAndSupportScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
}

/** Gives the customer server-backed panic, rating, and support workflows. */
export function SystemDriveCustomerSafetyRatingAndSupportScreen(
  properties: SystemDriveCustomerSafetyRatingAndSupportScreenProperties,
) {
  const queryClient = useQueryClient();
  const [subject, setSubject] = useState('');
  const [body, setBody] = useState('');
  const [rating, setRating] = useState(5);
  const activeTrip = useQuery({
    queryKey: ['customer', 'active-trip'],
    queryFn: () => properties.transport.requestAuthenticated<CustomerActiveTripResponseDTO>('/customer/trips/active'),
    retry: false,
  });
  const history = useQuery({
    queryKey: ['customer', 'trip-history'],
    queryFn: () => properties.transport.requestAuthenticated<PagedListResponseDTO<TripDTO>>('/customer/trips/history'),
  });
  const tickets = useQuery({
    queryKey: ['customer', 'support-tickets'],
    queryFn: () => properties.transport.requestAuthenticated<PagedListResponseDTO<SupportTicketDTO>>('/customer/support-tickets'),
  });
  const panic = useMutation({
    mutationFn: async (tripId: string) => {
      const location = await navigator.geolocation.getCurrentPosition.bind(navigator.geolocation);
      const position = await new Promise<GeolocationPosition>((resolve, reject) => location(resolve, reject));
      return properties.transport.requestAuthenticated(`/customer/trips/${tripId}/panic`, {
        method: 'POST', body: { lat: position.coords.latitude, lng: position.coords.longitude, accuracy_m: position.coords.accuracy },
      });
    },
  });
  const createTicket = useMutation({
    mutationFn: () => properties.transport.requestAuthenticated('/customer/support-tickets', {
      method: 'POST', body: { subject, category: 'general', priority: 'normal', body, client_request_id: SystemDrive_createIdempotencyRequestIdentifier() },
    }),
    onSuccess: () => { setSubject(''); setBody(''); void queryClient.invalidateQueries({ queryKey: ['customer', 'support-tickets'] }); },
  });
  const submitRating = useMutation({
    mutationFn: (tripId: string) => properties.transport.requestAuthenticated(`/customer/trips/${tripId}/rating`, {
      method: 'POST', body: { rating } satisfies CustomerTripRatingCreateRequestDTO,
    }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ['customer', 'trip-history'] }),
  });
  const submitSupport = (event: FormEvent) => { event.preventDefault(); createTicket.mutate(); };
  const completed = history.data?.items.find((trip) => trip.trip_state === 'completed');

  return <main className="system-drive-page">
    <section className="system-drive-panel">
      <h1>السلامة والمساعدة</h1>
      {activeTrip.data && <button className="system-drive-danger" onClick={() => panic.mutate(activeTrip.data!.id)} disabled={panic.isPending}>طوارئ: أرسل موقعي الآن</button>}
      {!activeTrip.data && <p>زر الطوارئ متاح أثناء الرحلة النشطة فقط.</p>}
      {panic.error && <p role="alert">تعذر مشاركة الموقع أو تسجيل البلاغ. اتصل بالطوارئ المحلية إن كان الخطر مباشرًا.</p>}
    </section>
    {completed && <section className="system-drive-panel">
      <h2>قيّم آخر رحلة مكتملة</h2>
      <label>التقييم<select value={rating} onChange={(event) => setRating(Number(event.target.value))}>{[5, 4, 3, 2, 1].map((value) => <option key={value} value={value}>{value}</option>)}</select></label>
      <button onClick={() => submitRating.mutate(completed.id)} disabled={submitRating.isPending}>إرسال التقييم</button>
      {submitRating.error && <p role="alert">لم يقبل الخادم التقييم؛ ربما تم تسجيله سابقًا.</p>}
    </section>}
    <section className="system-drive-panel">
      <h2>تذكرة دعم</h2>
      <form onSubmit={submitSupport} className="system-drive-form">
        <label>الموضوع<input value={subject} onChange={(event) => setSubject(event.target.value)} required maxLength={200} /></label>
        <label>التفاصيل<textarea value={body} onChange={(event) => setBody(event.target.value)} required maxLength={4000} /></label>
        <button disabled={createTicket.isPending}>إرسال التذكرة</button>
      </form>
      <p>التذاكر المفتوحة: {tickets.data?.total_items ?? 0}</p>
      {createTicket.error && <p role="alert">تعذر إنشاء التذكرة.</p>}
    </section>
  </main>;
}
