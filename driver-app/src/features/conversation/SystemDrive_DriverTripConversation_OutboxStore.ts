// تعليمات: مخزن outbox للسائق أثناء الانقطاعات القصيرة.
// يبقى في RAM فقط؛ الحقيقة الدائمة يعاد جلبها عبر driver.getTripConversation.

import { create } from 'zustand';

export interface SystemDriveDriverPendingMessage {
  client_message_id: string;
  trip_id: string;
  body: string;
  parent_message_id?: string;
  created_at: string;
  status: 'pending' | 'sending' | 'failed';
}

interface SystemDriveDriverConversationOutboxState {
  pending: SystemDriveDriverPendingMessage[];
  enqueue: (message: Omit<SystemDriveDriverPendingMessage, 'created_at' | 'status'>) => string;
  setStatus: (id: string, status: SystemDriveDriverPendingMessage['status']) => void;
  remove: (id: string) => void;
  pendingForTrip: (tripId: string) => SystemDriveDriverPendingMessage[];
}

/** FIFO in-memory queue يضمن idempotency عبر client_message_id. */
export const SystemDrive_useDriverConversationOutboxStore = create<SystemDriveDriverConversationOutboxState>((set, get) => ({
  pending: [],
  enqueue: (message) => {
    const entry: SystemDriveDriverPendingMessage = { ...message, created_at: new Date().toISOString(), status: 'pending' };
    set((state) => ({ pending: [...state.pending, entry] }));
    return entry.client_message_id;
  },
  setStatus: (id, status) => set((state) => ({ pending: state.pending.map((m) => (m.client_message_id === id ? { ...m, status } : m)) })),
  remove: (id) => set((state) => ({ pending: state.pending.filter((m) => m.client_message_id !== id) })),
  pendingForTrip: (tripId) => get().pending.filter((m) => m.trip_id === tripId),
}));
