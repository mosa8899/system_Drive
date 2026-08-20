// Customer booking feature: estimate and trip creation only.

import { FormEvent, useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import type {
  CustomerTripCreateRequestDTO,
  CustomerTripEstimateResponseDTO,
  SystemDriveAuthenticatedRestTransport,
} from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';

export interface SystemDriveCustomerBookingScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  onTripCreated: () => void;
}

/** Renders estimate and creation forms without duplicating fare or dispatch policy. */
export function SystemDriveCustomerBookingScreen(
  properties: SystemDriveCustomerBookingScreenProperties,
) {
  const [pickupLatitude, setPickupLatitude] = useState('32.8872');
  const [pickupLongitude, setPickupLongitude] = useState('13.1913');
  const [dropoffLatitude, setDropoffLatitude] = useState('32.9027');
  const [dropoffLongitude, setDropoffLongitude] = useState('13.1800');
  const [vehicleTypeId, setVehicleTypeId] = useState('');
  const [estimate, setEstimate] = useState<CustomerTripEstimateResponseDTO>();
  const estimateTrip = useMutation({
    mutationFn: () => properties.transport.requestAuthenticated<CustomerTripEstimateResponseDTO>('/customer/trips/estimate', {
      method: 'POST',
      body: {
        pickup: { lat: Number(pickupLatitude), lng: Number(pickupLongitude) },
        dropoff: { lat: Number(dropoffLatitude), lng: Number(dropoffLongitude) },
        vehicle_type_id: vehicleTypeId,
        client_request_id: SystemDrive_createIdempotencyRequestIdentifier(),
      },
    }),
    onSuccess: setEstimate,
  });
  const createTrip = useMutation({
    mutationFn: () => {
      if (!estimate) throw new Error('احصل على تقدير قبل تأكيد الطلب');
      const request: CustomerTripCreateRequestDTO = {
        pickup: { lat: Number(pickupLatitude), lng: Number(pickupLongitude) },
        dropoff: { lat: Number(dropoffLatitude), lng: Number(dropoffLongitude) },
        vehicle_type_id: vehicleTypeId,
        payment_method: 'cash',
        estimate_id: estimate.estimate_id,
        client_request_id: SystemDrive_createIdempotencyRequestIdentifier(),
      };
      return properties.transport.requestAuthenticated('/customer/trips', { method: 'POST', body: request });
    },
    onSuccess: properties.onTripCreated,
  });
  const submitEstimate = (event: FormEvent) => { event.preventDefault(); estimateTrip.mutate(); };

  return <section className="system-drive-panel">
    <h2>اطلب رحلة</h2>
    <form onSubmit={submitEstimate} className="system-drive-form">
      <label>نوع المركبة<input value={vehicleTypeId} onChange={(event) => setVehicleTypeId(event.target.value)} required /></label>
      <label>خط عرض الانطلاق<input inputMode="decimal" value={pickupLatitude} onChange={(event) => setPickupLatitude(event.target.value)} required /></label>
      <label>خط طول الانطلاق<input inputMode="decimal" value={pickupLongitude} onChange={(event) => setPickupLongitude(event.target.value)} required /></label>
      <label>خط عرض الوجهة<input inputMode="decimal" value={dropoffLatitude} onChange={(event) => setDropoffLatitude(event.target.value)} required /></label>
      <label>خط طول الوجهة<input inputMode="decimal" value={dropoffLongitude} onChange={(event) => setDropoffLongitude(event.target.value)} required /></label>
      <button disabled={estimateTrip.isPending}>احصل على تقدير</button>
    </form>
    {estimate && <div className="system-drive-summary">
      <p>التكلفة: {estimate.quoted_total_fare} {estimate.quoted_currency}</p>
      <p>المسافة: {estimate.estimated_distance_km} كم · الزمن: {estimate.estimated_duration_min} د</p>
      {estimate.routing_confidence === 'low' && <p role="status">المسافة والوقت تقديريان حاليًا.</p>}
      <button onClick={() => createTrip.mutate()} disabled={createTrip.isPending}>تأكيد الطلب</button>
    </div>}
    {estimateTrip.error || createTrip.error ? <p role="alert">تعذر إتمام الطلب. لم يُنشأ أي سعر محلي بديل.</p> : null}
  </section>;
}
