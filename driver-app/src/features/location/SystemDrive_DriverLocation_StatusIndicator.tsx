// تعليمات: مؤشر حالة GPS وإعادة الإرسال للسائق.
// يعرض عدد العينات المؤقتة وزر flush يدوي ويعتمد على hook التخزين.

import { useQuery } from '@tanstack/react-query';
import type { DriverStatusDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_useDriverLocationBatchingAndRecovery } from './SystemDrive_DriverLocation_BatchingAndRecovery_Hook';
import { SystemDrive_useDriverLocationBufferStore } from './SystemDrive_DriverLocation_BufferStore';

export interface SystemDriveDriverLocationStatusIndicatorProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  activeTripId?: string;
  isRealtimeConnected: boolean;
  driverState?: string;
}

/**
 * يعرض حالة اتصال GPS ويتيح إعادة إرسال يدوية للعينات المؤقتة.
 */
export function SystemDriveDriverLocationStatusIndicator(properties: SystemDriveDriverLocationStatusIndicatorProperties) {
  const statusQuery = useQuery({
    queryKey: ['driver', 'status'],
    queryFn: () => properties.transport.requestAuthenticated<DriverStatusDTO>('/driver/status'),
    retry: false,
  });
  const effectiveState = properties.driverState ?? statusQuery.data?.driver_state;
  const hook = SystemDrive_useDriverLocationBatchingAndRecovery({ ...properties, driverState: effectiveState });
  const { samples } = SystemDrive_useDriverLocationBufferStore();
  return <section className="system-drive-panel">
    <h2>الموقع المباشر</h2>
    <p>الحالة: {effectiveState ?? 'غير معروفة'} {statusQuery.isLoading ? '— يتحقق…' : ''}</p>
    <p>العينات المؤقتة: {samples.length} {samples.length > 0 && !properties.isRealtimeConnected ? '(بانتظار reconnect لإرسال batch)' : ''}</p>
    <div className="system-drive-actions">
      <button onClick={() => void hook.flushBatch()} disabled={samples.length === 0}>إعادة إرسال العينات المتراكمة</button>
      <button className="system-drive-muted" onClick={() => hook.startTracking()}>بدء التتبع</button>
      <button className="system-drive-muted" onClick={() => hook.stopTracking()}>إيقاف التتبع</button>
    </div>
    {!properties.isRealtimeConnected && samples.length > 0 && <p role="status">سيُرسل المخزّن تلقائيًا عند عودة الاتصال عبر driver.publishBatchLocation.</p>}
  </section>;
}
