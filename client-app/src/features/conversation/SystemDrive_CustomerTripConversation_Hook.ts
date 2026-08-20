// تعليمات: Hook مخصص لمحادثة رحلة العميل.
// يملك قراءة المحادثة عبر TanStack Query، وإرسال الرسائل idempotent مع outbox،
// وإعادة الإرسال بعد reconnect، وإبطال الاستعلام عند وصول WS trip.message_created.

import { useCallback, useEffect } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type {
  SystemDriveAuthenticatedRestTransport,
  TripConversationReadResponseDTO,
  TripMessageDTO,
} from '@system-drive/shared';
import { SystemDrive_createIdempotencyRequestIdentifier } from '@system-drive/shared';
import { SystemDrive_useCustomerConversationOutboxStore } from './SystemDrive_CustomerTripConversation_OutboxStore';

/**
 * يدير محادثة رحلة العميل بعد driver_assigned.
 * @param transport - قناة REST المصدّقة
 * @param tripId - معرف الرحلة الحالية
 * @param isRealtimeConnected - هل اتصال WebSocket حي؟ إن لم يكن، تبقى الرسائل في outbox
 */
export function SystemDrive_useCustomerTripConversation(
  transport: SystemDriveAuthenticatedRestTransport,
  tripId: string | undefined,
  isRealtimeConnected: boolean,
) {
  const queryClient = useQueryClient();
  const { pending, enqueue, setStatus, remove, pendingForTrip } = SystemDrive_useCustomerConversationOutboxStore();

  const conversationQuery = useQuery({
    queryKey: ['customer', 'conversation', tripId],
    enabled: Boolean(tripId),
    retry: false,
    queryFn: () => transport.requestAuthenticated<TripConversationReadResponseDTO>(`/customer/trips/${tripId}/conversation`),
  });

  const sendMutation = useMutation({
    mutationFn: async (input: { body: string; parentMessageId?: string; clientMessageId: string }) => {
      if (!tripId) throw new Error('tripId مطلوب');
      setStatus(input.clientMessageId, 'sending');
      const result = await transport.requestAuthenticated<TripMessageDTO>(`/customer/trips/${tripId}/conversation/messages`, {
        method: 'POST',
        body: { body: input.body, client_message_id: input.clientMessageId, parent_message_id: input.parentMessageId },
      });
      return { clientMessageId: input.clientMessageId, result };
    },
    onSuccess: ({ clientMessageId }) => {
      remove(clientMessageId);
      void queryClient.invalidateQueries({ queryKey: ['customer', 'conversation', tripId] });
    },
    onError: (_error, variables) => {
      setStatus(variables.clientMessageId, 'failed');
    },
  });

  /**
   * يرسل رسالة جديدة مع توليد client_message_id قبل الشبكة لضمان idempotency.
   * تُحفظ الرسالة في outbox أولًا؛ إذا كان الجهاز offline تبقى pending.
   */
  const sendMessage = useCallback(async (body: string, parentMessageId?: string) => {
    if (!tripId || !body.trim()) return;
    const clientMessageId = SystemDrive_createIdempotencyRequestIdentifier();
    enqueue({ client_message_id: clientMessageId, trip_id: tripId, body, parent_message_id: parentMessageId });
    if (!isRealtimeConnected && !navigator.onLine) {
      setStatus(clientMessageId, 'failed');
      return;
    }
    await sendMutation.mutateAsync({ body, parentMessageId, clientMessageId });
  }, [tripId, isRealtimeConnected, enqueue, setStatus, sendMutation]);

  /**
   * يعيد إرسال كل الرسائل المتعثرة FIFO بعد عودة الاتصال.
   */
  const flushOutbox = useCallback(async () => {
    if (!tripId || !isRealtimeConnected) return;
    const pendingForThis = pendingForTrip(tripId).filter((m) => m.status === 'failed' || m.status === 'pending');
    for (const message of pendingForThis) {
      try {
        setStatus(message.client_message_id, 'sending');
        await transport.requestAuthenticated<TripMessageDTO>(`/customer/trips/${tripId}/conversation/messages`, {
          method: 'POST',
          body: { body: message.body, client_message_id: message.client_message_id, parent_message_id: message.parent_message_id },
        });
        remove(message.client_message_id);
      } catch {
        setStatus(message.client_message_id, 'failed');
        break;
      }
    }
    if (pendingForThis.length > 0) void queryClient.invalidateQueries({ queryKey: ['customer', 'conversation', tripId] });
  }, [tripId, isRealtimeConnected, pendingForTrip, setStatus, remove, transport, queryClient]);

  useEffect(() => {
    if (isRealtimeConnected) void flushOutbox();
  }, [isRealtimeConnected, flushOutbox]);

  /** يُستدعى من Root عند وصول trip.message_created عبر WS لإبطال cache. */
  const onRealtimeMessageCreated = useCallback(() => {
    void queryClient.invalidateQueries({ queryKey: ['customer', 'conversation', tripId] });
  }, [queryClient, tripId]);

  return { conversationQuery, sendMessage, sendMutation, pending: tripId ? pendingForTrip(tripId) : [], flushOutbox, onRealtimeMessageCreated };
}
