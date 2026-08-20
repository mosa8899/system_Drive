// تعليمات: شاشة محادثة رحلة العميل بعد الإسناد.
// تعرض تسلسل الرسائل server-side monotonic، وتسمح بالإرسال مع outbox للانقطاع القصير.
// لا تُظهر سجل المحادثة للإدارة ولا تخزّن raw secrets.

import { FormEvent, useState } from 'react';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_useCustomerTripConversation } from './SystemDrive_CustomerTripConversation_Hook';

export interface SystemDriveCustomerTripConversationScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
  tripId: string | undefined;
  isRealtimeConnected: boolean;
}

/**
 * يعرض محادثة الرحلة ويتيح إرسال رسالة جديدة.
 * @param transport - قناة REST
 * @param tripId - معرف الرحلة النشطة أو undefined قبل الإسناد
 * @param isRealtimeConnected - حالة WS لتقرير outbox
 */
export function SystemDriveCustomerTripConversationScreen(properties: SystemDriveCustomerTripConversationScreenProperties) {
  const [body, setBody] = useState('');
  const { conversationQuery, sendMessage, pending } = SystemDrive_useCustomerTripConversation(
    properties.transport,
    properties.tripId,
    properties.isRealtimeConnected,
  );

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const text = body.trim();
    if (!text) return;
    setBody('');
    await sendMessage(text);
  };

  if (!properties.tripId) return <section className="system-drive-panel"><p>المحادثة متاحة بعد إسناد سائق لرحلتك.</p></section>;
  if (conversationQuery.isLoading) return <section className="system-drive-panel"><p>جاري تحميل المحادثة…</p></section>;
  if (conversationQuery.isError) return <section className="system-drive-panel"><p role="alert">المحادثة غير متاحة الآن ({String((conversationQuery.error as Error).message)}).</p></section>;

  const data = conversationQuery.data;
  if (!data) return <section className="system-drive-panel"><p>لا توجد محادثة بعد.</p></section>;

  const isFrozen = data.conversation.state !== 'active';
  return <section className="system-drive-panel">
    <h2>محادثة الرحلة</h2>
    <p>الحالة: {data.conversation.state}{isFrozen ? ' — الرسائل مجمّدة بعد نهاية الرحلة' : ''}</p>
    <ul className="system-drive-message-list" aria-live="polite">
      {data.messages.map((message) => (
        <li key={message.message_id} className={message.sender_role === 'customer' ? 'system-drive-message-own' : 'system-drive-message-peer'}>
          <span>{message.sender_role === 'customer' ? 'أنت' : 'السائق'}: {message.body}</span>
          <time dateTime={message.sent_at}>{new Date(message.sent_at).toLocaleString('ar-LY')}</time>
          <small>#{message.sequence_number}</small>
        </li>
      ))}
    </ul>
    {pending.length > 0 && <p role="status">رسائل قيد الإرسال: {pending.length}</p>}
    {!isFrozen && <form onSubmit={submit} className="system-drive-form">
      <label>رسالتك<textarea value={body} onChange={(e) => setBody(e.target.value)} maxLength={2000} required disabled={isFrozen} /></label>
      <button disabled={!body.trim()}>إرسال</button>
      {!properties.isRealtimeConnected && <p role="status">أنت غير متصل حاليًا؛ ستُرسل الرسالة تلقائيًا بعد عودة الاتصال.</p>}
    </form>}
    {isFrozen && <p>المحادثة مجمّدة. سيحتفظ النظام بها {data.conversation.retention_until ? `حتى ${new Date(data.conversation.retention_until).toLocaleDateString('ar-LY')}` : '30 يومًا'} أو لمدة النزاع إن وُجد.</p>}
  </section>;
}
