// Driver emergency and owner-only support workflows.

import { FormEvent, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { DriverActiveTripDTO, PagedListResponseDTO, SupportTicketDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';

export interface SystemDriveDriverSafetyAndSupportScreenProperties { transport: SystemDriveAuthenticatedRestTransport; }

/** Renders driver panic and support flows using server-authoritative trip membership. */
export function SystemDriveDriverSafetyAndSupportScreen(properties: SystemDriveDriverSafetyAndSupportScreenProperties) {
  const queryClient = useQueryClient();
  const [subject, setSubject] = useState('');
  const [body, setBody] = useState('');
  const activeTrip = useQuery({ queryKey: ['driver', 'active-trip'], queryFn: () => properties.transport.requestAuthenticated<DriverActiveTripDTO>('/driver/trips/active'), retry: false });
  const tickets = useQuery({ queryKey: ['driver', 'support-tickets'], queryFn: () => properties.transport.requestAuthenticated<PagedListResponseDTO<SupportTicketDTO>>('/driver/support-tickets') });
  const panic = useMutation({
    mutationFn: async (tripId: string) => {
      const position = await new Promise<GeolocationPosition>((resolve, reject) => navigator.geolocation.getCurrentPosition(resolve, reject));
      return properties.transport.requestAuthenticated(`/driver/trips/${tripId}/panic`, { method: 'POST', body: { lat: position.coords.latitude, lng: position.coords.longitude, accuracy_m: position.coords.accuracy } });
    },
  });
  const createTicket = useMutation({
    mutationFn: () => properties.transport.requestAuthenticated('/driver/support-tickets', { method: 'POST', body: { subject, category: 'driver_operations', priority: 'normal', body, trip_id: activeTrip.data?.trip_id, client_request_id: SystemDrive_createIdempotencyRequestIdentifier() } }),
    onSuccess: () => { setSubject(''); setBody(''); void queryClient.invalidateQueries({ queryKey: ['driver', 'support-tickets'] }); },
  });
  const submitSupport = (event: FormEvent) => { event.preventDefault(); createTicket.mutate(); };
  return <main className="system-drive-page">
    <section className="system-drive-panel"><h1>السلامة والمساعدة</h1>
      {activeTrip.data ? <button className="system-drive-danger" onClick={() => panic.mutate(activeTrip.data!.trip_id)} disabled={panic.isPending}>طوارئ: أرسل موقعي الآن</button> : <p>زر الطوارئ متاح أثناء رحلة مسندة فقط.</p>}
      {panic.error && <p role="alert">تعذر تسجيل البلاغ. اتصل بالطوارئ المحلية إن كان الخطر مباشرًا.</p>}
    </section>
    <section className="system-drive-panel"><h2>تذكرة دعم</h2>
      <form onSubmit={submitSupport} className="system-drive-form"><label>الموضوع<input value={subject} onChange={(event) => setSubject(event.target.value)} required maxLength={200} /></label><label>التفاصيل<textarea value={body} onChange={(event) => setBody(event.target.value)} required maxLength={4000} /></label><button disabled={createTicket.isPending}>إرسال التذكرة</button></form>
      <p>التذاكر المفتوحة: {tickets.data?.total_items ?? 0}</p>{createTicket.error && <p role="alert">تعذر إنشاء التذكرة.</p>}
    </section>
  </main>;
}
