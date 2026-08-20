// تعليمات: Hook محادثة السائق — يتعامل مع القراءة idempotent وإعادة الإرسال بعد reconnect.

import { useCallback, useEffect } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { SystemDriveAuthenticatedRestTransport, TripConversationReadResponseDTO, TripMessageDTO } from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';
import { SystemDrive_useDriverConversationOutboxStore } from './SystemDrive_DriverTripConversation_OutboxStore';

/**
 * يدير محادثة السائق المرتبط برحلة.
 * @param transport - قناة REST المصدّقة
 * @param tripId - معرف الرحلة النشطة
 * @param isRealtimeConnected - حالة WS الحديثة
 */
export function SystemDrive_useDriverTripConversation(
  transport: SystemDriveAuthenticatedRestTransport,
  tripId: string | undefined,
  isRealtimeConnected: boolean,
) {
  const queryClient = useQueryClient();
  const { pending, enqueue, setStatus, remove, pendingForTrip } = SystemDrive_useDriverConversationOutboxStore();

  const conversationQuery = useQuery({
    queryKey: ['driver', 'conversation', tripId],
    enabled: Boolean(tripId),
    retry: false,
    queryFn: () => transport.requestAuthenticated<TripConversationReadResponseDTO>(`/driver/trips/${tripId}/conversation`),
  });

  const sendMutation = useMutation({
    mutationFn: async (input: { body: string; parentMessageId?: string; clientMessageId: string }) => {
      if (!tripId) throw new Error('tripId مطلوب');
      setStatus(input.clientMessageId, 'sending');
      const result = await transport.requestAuthenticated<TripMessageDTO>(`/driver/trips/${tripId}/conversation/messages`, {
        method: 'POST',
        body: { body: input.body, client_message_id: input.clientMessageId, parent_message_id: input.parentMessageId },
      });
      return { clientMessageId: input.clientMessageId, result };
    },
    onSuccess: ({ clientMessageId }) => {
      remove(clientMessageId);
      void queryClient.invalidateQueries({ queryKey: ['driver', 'conversation', tripId] });
    },
    onError: (_error, vars) => setStatus(vars.clientMessageId, 'failed'),
  });

  const sendMessage = useCallback(async (body: string, parentMessageId?: string) => {
    if (!tripId || !body.trim()) return;
    const clientMessageId = SystemDrive_createIdempotencyRequestIdentifier();
    enqueue({ client_message_id: clientMessageId, trip_id: tripId, body, parent_message_id: parentMessageId });
    if (!isRealtimeConnected && !navigator.onLine) { setStatus(clientMessageId, 'failed'); return; }
    await sendMutation.mutateAsync({ body, parentMessageId, clientMessageId });
  }, [tripId, isRealtimeConnected, enqueue, setStatus, sendMutation]);

  const flushOutbox = useCallback(async () => {
    if (!tripId || !isRealtimeConnected) return;
    const pendingForThis = pendingForTrip(tripId).filter((m) => m.status !== 'sending');
    for (const message of pendingForThis) {
      try {
        setStatus(message.client_message_id, 'sending');
        await transport.requestAuthenticated<TripMessageDTO>(`/driver/trips/${tripId}/conversation/messages`, {
          method: 'POST',
          body: { body: message.body, client_message_id: message.client_message_id, parent_message_id: message.parent_message_id },
        });
        remove(message.client_message_id);
      } catch {
        setStatus(message.client_message_id, 'failed');
        break;
      }
    }
    if (pendingForThis.length > 0) void queryClient.invalidateQueries({ queryKey: ['driver', 'conversation', tripId] });
  }, [tripId, isRealtimeConnected, pendingForTrip, setStatus, remove, transport, queryClient]);

  useEffect(() => { if (isRealtimeConnected) void flushOutbox(); }, [isRealtimeConnected, flushOutbox]);

  const onRealtimeMessageCreated = useCallback(() => {
    void queryClient.invalidateQueries({ queryKey: ['driver', 'conversation', tripId] });
  }, [queryClient, tripId]);

  return { conversationQuery, sendMessage, sendMutation, pending: tripId ? pendingForTrip(tripId) : [], flushOutbox, onRealtimeMessageCreated };
}
