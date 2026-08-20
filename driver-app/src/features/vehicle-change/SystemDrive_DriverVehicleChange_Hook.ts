// تعليمات: Hook لطلبات تغيير مركبة السائق.
// يعرض قائمة الطلبات الخاصة بالسائق ويتيح إنشاء طلب جديد pending.
// لا يمس الرحلات القديمة ولا يعيد كتابة driver_vehicle_history محليًا.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { DriverVehicleChangeRequestDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';

/**
 * يدير طلبات تغيير المركبة للسائق الحالي.
 * @param transport - قناة REST المصدّقة
 */
export function SystemDrive_useDriverVehicleChange(transport: SystemDriveAuthenticatedRestTransport) {
  const queryClient = useQueryClient();

  const listQuery = useQuery({
    queryKey: ['driver', 'vehicle-change-requests'],
    queryFn: async () => {
      const data = await transport.requestAuthenticated<{ items?: DriverVehicleChangeRequestDTO[] } | DriverVehicleChangeRequestDTO[]>('/driver/vehicle-change-requests');
      // عقد الاختبار قد يعيد array أو paged envelope
      if (Array.isArray(data)) return data as DriverVehicleChangeRequestDTO[];
      const paged = data as { items: DriverVehicleChangeRequestDTO[] };
      return paged.items ?? [];
    },
  });

  const createMutation = useMutation({
    mutationFn: (body: { requested_vehicle_type_id: string; reason: string; note?: string }) =>
      transport.requestAuthenticated<DriverVehicleChangeRequestDTO>('/driver/vehicle-change-requests', { method: 'POST', body }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ['driver', 'vehicle-change-requests'] }),
  });

  return { listQuery, createMutation };
}
