// تعليمات: مخزن outbox خفيف للرسائل أثناء انقطاع الشبكة القصير.
// يدار عبر Zustand ويبقى في الذاكرة فقط؛ يعاد بناؤه من الخادم عبر getActiveTrip/getTripConversation عند reconnect.

import { create } from 'zustand';

export interface SystemDriveCustomerPendingMessage {
  client_message_id: string;
  trip_id: string;
  body: string;
  parent_message_id?: string;
  created_at: string;
  status: 'pending' | 'sending' | 'failed';
}

interface SystemDriveCustomerConversationOutboxState {
  pending: SystemDriveCustomerPendingMessage[];
  /** يضيف رسالة للطابور قبل إرسالها للخادم. */
  enqueue: (message: Omit<SystemDriveCustomerPendingMessage, 'created_at' | 'status'>) => string;
  /** يحدّث حالة رسالة معينة. */
  setStatus: (clientMessageId: string, status: SystemDriveCustomerPendingMessage['status']) => void;
  /** يحذف رسالة تم تأكيدها من الخادم. */
  remove: (clientMessageId: string) => void;
  /** يعيد كل الرسائل المتعلقة برحلة ما. */
  pendingForTrip: (tripId: string) => SystemDriveCustomerPendingMessage[];
}

/**
 * مخزن outbox: يبقى في RAM فقط ولا يستبدل الحقيقة الدائمة.
 * عند reconnect يعيد Hook إرسال الرسائل pending عبر REST بترتيب FIFO.
 */
export const SystemDrive_useCustomerConversationOutboxStore = create<SystemDriveCustomerConversationOutboxState>((set, get) => ({
  pending: [],
  enqueue: (message) => {
    const entry: SystemDriveCustomerPendingMessage = {
      ...message,
      created_at: new Date().toISOString(),
      status: 'pending',
    };
    set((state) => ({ pending: [...state.pending, entry] }));
    return entry.client_message_id;
  },
  setStatus: (id, status) => set((state) => ({
    pending: state.pending.map((m) => (m.client_message_id === id ? { ...m, status } : m)),
  })),
  remove: (id) => set((state) => ({ pending: state.pending.filter((m) => m.client_message_id !== id) })),
  pendingForTrip: (tripId) => get().pending.filter((m) => m.trip_id === tripId),
}));
