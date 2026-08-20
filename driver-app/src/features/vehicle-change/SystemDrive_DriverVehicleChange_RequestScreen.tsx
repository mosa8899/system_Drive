// تعليمات: شاشة طلب تغيير مركبة السائق.
// تعرض سجل الطلبات وتتيح إنشاء طلب pending؛ المراجعة تتم عبر /api/admin/vehicle-kyc-reset-requests/{id}/review.

import { FormEvent, useState } from 'react';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_useDriverVehicleChange } from './SystemDrive_DriverVehicleChange_Hook';

export interface SystemDriveDriverVehicleChangeRequestScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
}

/**
 * يعرض طلبات تغيير المركبة ويسمح بإنشاء طلب جديد.
 */
export function SystemDriveDriverVehicleChangeRequestScreen(properties: SystemDriveDriverVehicleChangeRequestScreenProperties) {
  const { listQuery, createMutation } = SystemDrive_useDriverVehicleChange(properties.transport);
  const [vehicleTypeId, setVehicleTypeId] = useState('');
  const [reason, setReason] = useState('');

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!vehicleTypeId.trim() || !reason.trim()) return;
    createMutation.mutate({ requested_vehicle_type_id: vehicleTypeId.trim(), reason: reason.trim() });
  };

  if (listQuery.isLoading) return <section className="system-drive-panel"><p>تحميل طلبات المركبة…</p></section>;
  if (listQuery.isError) return <section className="system-drive-panel"><p role="alert">تعذر تحميل الطلبات.</p></section>;

  const items = listQuery.data ?? [];
  return <main className="system-drive-page">
    <section className="system-drive-panel">
      <h1>تغيير المركبة</h1>
      <p>تغيير المركبة لا يحذف حسابك ولا يمس سجل رحلاتك القديم؛ قد يتطلب reset وKYC جديد عند الموافقة.</p>
      <form onSubmit={submit} className="system-drive-form">
        <label>نوع المركبة المطلوب<input value={vehicleTypeId} onChange={(e) => setVehicleTypeId(e.target.value)} required placeholder="veh_moto أو veh_sedan ..." /></label>
        <label>السبب<textarea value={reason} onChange={(e) => setReason(e.target.value)} required maxLength={500} /></label>
        <button disabled={createMutation.isPending}>إرسال الطلب</button>
        {createMutation.error && <p role="alert">رفض الخادم الطلب.</p>}
        {createMutation.isSuccess && <p role="status">تم إنشاء الطلب بحالة pending.</p>}
      </form>
    </section>
    <section className="system-drive-panel">
      <h2>طلباتي</h2>
      {items.length === 0 ? <p>لا توجد طلبات حتى الآن.</p> : <ul>
        {items.map((item) => <li key={item.id}>{item.requested_vehicle_type_id} · {item.status} · {new Date(item.created_at).toLocaleString('ar-LY')} · {item.reason}</li>)}
      </ul>}
    </section>
  </main>;
}
