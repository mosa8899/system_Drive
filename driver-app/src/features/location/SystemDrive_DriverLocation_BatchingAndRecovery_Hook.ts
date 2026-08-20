// تعليمات: Hook لتتبع GPS الدفعي، النشر الحي كل 3 ثوانٍ، والتخزين المؤقت ثم batch recovery بعد reconnect.
// يستخدم navigator.geolocation عند توفره، ويدير buffer عبر Zustand.
// جميع القرارات المتعلقة بالمطابقة أو queue تبقى server-side.

import { useCallback, useEffect, useRef } from 'react';
import type { DriverLocationUpdateRequestDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';
import { SystemDrive_useDriverLocationBufferStore } from './SystemDrive_DriverLocation_BufferStore';

export interface SystemDriveDriverLocationHookOptions {
  transport: SystemDriveAuthenticatedRestTransport;
  activeTripId?: string;
  isRealtimeConnected: boolean;
  driverState?: string;
}

/**
 * يدير دورة حياة GPS للسائق.
 * @param transport - قناة REST المصدّقة
 * @param activeTripId - معرف الرحلة النشطة لو وجد (يُرفق مع العينة)
 * @param isRealtimeConnected - حالة WS لاستئناف batch
 * @param driverState - حالة السائق الحالية لتحديد هل ننشر أم نتوقف
 * @returns دوال النشر والعينات المؤقتة وإحصائيات الbuffer
 */
export function SystemDrive_useDriverLocationBatchingAndRecovery(options: SystemDriveDriverLocationHookOptions) {
  const { transport, activeTripId, isRealtimeConnected, driverState } = options;
  const { samples, push, clear } = SystemDrive_useDriverLocationBufferStore();
  const watchIdRef = useRef<number | null>(null);

  /**
   * ينشر عينة واحدة فوريًا؛ إن فشل يضعها في الbuffer.
   */
  const publishSingle = useCallback(async (sample: DriverLocationUpdateRequestDTO) => {
    try {
      await transport.requestAuthenticated('/driver/location', { method: 'POST', body: sample });
    } catch {
      push(sample);
    }
  }, [transport, push]);

  /**
   * يرسل كل العينات المتراكمة مرتبة زمنيًا عبر batch endpoint (reconnect compensation).
   */
  const flushBatch = useCallback(async () => {
    if (samples.length === 0) return;
    const ordered = [...samples].sort((a, b) => new Date(a.recorded_at).getTime() - new Date(b.recorded_at).getTime());
    try {
      await transport.requestAuthenticated('/driver/location/batch', {
        method: 'POST',
        body: { samples: ordered, trip_id: activeTripId, client_request_id: SystemDrive_createIdempotencyRequestIdentifier() },
      });
      clear();
    } catch {
      // يبقى الbuffer للمحاولة التالية
    }
  }, [samples, transport, activeTripId, clear]);

  const handlePosition = useCallback((position: GeolocationPosition) => {
    const sample: DriverLocationUpdateRequestDTO = {
      lat: position.coords.latitude,
      lng: position.coords.longitude,
      accuracy_m: position.coords.accuracy,
      recorded_at: new Date().toISOString(),
      trip_id: activeTripId,
      heading_deg: position.coords.heading ?? undefined,
      speed_kph: position.coords.speed ? position.coords.speed * 3.6 : undefined,
      client_request_id: SystemDrive_createIdempotencyRequestIdentifier(),
    };
    if (!navigator.onLine) { push(sample); return; }
    void publishSingle(sample);
  }, [activeTripId, push, publishSingle]);

  const startTracking = useCallback(() => {
    if (!('geolocation' in navigator)) return;
    if (watchIdRef.current !== null) return;
    watchIdRef.current = navigator.geolocation.watchPosition(handlePosition, () => undefined, { enableHighAccuracy: true, maximumAge: 3000, timeout: 8000 });
  }, [handlePosition]);

  const stopTracking = useCallback(() => {
    if (watchIdRef.current !== null) { navigator.geolocation.clearWatch(watchIdRef.current); watchIdRef.current = null; }
  }, []);

  useEffect(() => {
    const shouldTrack = driverState === 'online_idle' || driverState === 'dispatch_pending' || driverState === 'assigned' || driverState === 'on_trip';
    if (shouldTrack) startTracking();
    else stopTracking();
    return stopTracking;
  }, [driverState, startTracking, stopTracking]);

  useEffect(() => {
    if (isRealtimeConnected) void flushBatch();
  }, [isRealtimeConnected, flushBatch]);

  useEffect(() => {
    const onOnline = () => void flushBatch();
    window.addEventListener('online', onOnline);
    return () => window.removeEventListener('online', onOnline);
  }, [flushBatch]);

  return { samples, publishSingle, flushBatch, startTracking, stopTracking };
}
