// تعليمات: شاشة محادثة السائق — تعرض تسلسل الرسائل وتجميدها بعد اكتمال الرحلة.

import { FormEvent, useState } from 'react';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_useDriverTripConversation } from './SystemDrive_DriverTripConversation_Hook';

export interface SystemDriveDriverTripConversationScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  tripId: string | undefined;
  isRealtimeConnected: boolean;
}

/**
 * محادثة السائق ضمن سياق الرحلة فقط.
 * @param transport - قناة REST المصدّقة
 * @param tripId - معرف الرحلة أو undefined قبل الإسناد
 * @param isRealtimeConnected - حالة WS
 */
export function SystemDriveDriverTripConversationScreen(properties: SystemDriveDriverTripConversationScreenProperties) {
  const [body, setBody] = useState('');
  const { conversationQuery, sendMessage, pending } = SystemDrive_useDriverTripConversation(properties.transport, properties.tripId, properties.isRealtimeConnected);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const text = body.trim();
    if (!text) return;
    setBody('');
    await sendMessage(text);
  };

  if (!properties.tripId) return <section className="system-drive-panel"><p>المحادثة متاحة بعد قبولك لعرض رحلة.</p></section>;
  if (conversationQuery.isLoading) return <section className="system-drive-panel"><p>تحميل المحادثة…</p></section>;
  if (conversationQuery.isError) return <section className="system-drive-panel"><p role="alert">المحادثة غير متاحة.</p></section>;
  const data = conversationQuery.data;
  if (!data) return <section className="system-drive-panel"><p>لا توجد محادثة بعد.</p></section>;
  const isFrozen = data.conversation.state !== 'active';
  return <section className="system-drive-panel">
    <h2>محادثة الرحلة</h2>
    <p>الحالة: {data.conversation.state}</p>
    <ul className="system-drive-message-list" aria-live="polite">
      {data.messages.map((message) => (
        <li key={message.message_id} className={message.sender_role === 'driver' ? 'system-drive-message-own' : 'system-drive-message-peer'}>
          <span>{message.sender_role === 'driver' ? 'أنت' : 'العميل'}: {message.body}</span>
          <time dateTime={message.sent_at}>{new Date(message.sent_at).toLocaleString('ar-LY')}</time>
        </li>
      ))}
    </ul>
    {pending.length > 0 && <p role="status">رسائل قيد الإرسال: {pending.length}</p>}
    {!isFrozen && <form onSubmit={submit} className="system-drive-form">
      <label>رسالتك<textarea value={body} onChange={(e) => setBody(e.target.value)} maxLength={2000} required /></label>
      <button disabled={!body.trim()}>إرسال</button>
      {!properties.isRealtimeConnected && <p role="status">ستُرسل تلقائيًا بعد عودة الاتصال.</p>}
    </form>}
    {isFrozen && <p>المحادثة مجمّدة بعد نهاية الرحلة.</p>}
  </section>;
}
