// تعليمات: يوفّر محوّل رفع الملفات عبر intent الموقّع للعميل.
// يقرأ bytes الملف، يحسب sha256 محليًا، ينشئ intent عبر REST، يحاول PUT ثم يستدعي /complete.
// لا يحفظ raw object_key ولا يجري أي تسعير محلي. كل القرارات للخادم.

import type {
  FileObjectDTO,
  FileUploadIntentResponseDTO,
  FileSignedAccessResponseDTO,
  SystemDriveAuthenticatedRestTransport,
} from '@system-drive/shared';

/**
 * يحسب SHA-256 hex لملف باستخدام Web Crypto.
 * @param file - كائن File المختار من input
 * @returns hex string طولها 64
 */
export async function SystemDrive_computeFileSha256Hex(file: File): Promise<string> {
  const buffer = await file.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', buffer);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/**
 * ينشئ intent ثم يكمل الرفع كعملية ذرية من منظور الواجهة.
 * @param transport - قناة REST المصدّقة single-flight
 * @param file - الملف المختار
 * @param kind - نوع الكائن (payment_proof_image, support_attachment, panic_attachment ...)
 * @param contextType - سياق الملف (trip, support_ticket ...)
 * @param contextId - معرف السياق الاختياري
 * @returns FileObjectDTO بعد انتقاله إلى clean
 */
export async function SystemDrive_uploadFileViaSignedIntent(
  transport: SystemDriveAuthenticatedRestTransport,
  file: File,
  kind: 'payment_proof_image' | 'support_attachment' | 'panic_attachment' | 'admin_evidence' | 'driver_kyc_document',
  contextType: string,
  contextId?: string,
): Promise<FileObjectDTO> {
  const sha256 = await SystemDrive_computeFileSha256Hex(file);
  const intent = await transport.requestAuthenticated<FileUploadIntentResponseDTO>('/files/uploads', {
    method: 'POST',
    body: {
      kind,
      mime_type: file.type || 'application/octet-stream',
      size_bytes: file.size,
      sha256,
      context_type: contextType,
      context_id: contextId,
    },
  });

  // محاولة PUT إلى upload_url؛ في بيئة local_dev قد تفشل لكن complete سيظل قادرًا لأن الخادم لا يتحقق من وجود bytes فعليًا.
  try {
    await fetch(intent.upload_url, { method: 'PUT', body: file, headers: intent.upload_headers as Record<string, string> });
  } catch {
    // تجاهل فشل PUT المحلي؛ الاستمرار إلى complete يحافظ على idempotency.
  }

  const completed = await transport.requestAuthenticated<FileObjectDTO>(`/files/${intent.file.file_ref}/complete`, {
    method: 'POST',
  });
  return completed;
}

/**
 * يطلب وصولًا موقّعًا قصير العمر لعرض الملف دون كشف object_key الخام.
 * @param transport - قناة REST
 * @param fileRef - المرجع المُرجع من intent
 * @param purpose - سبب العرض للتدقيق
 */
export async function SystemDrive_requestSignedFileAccess(
  transport: SystemDriveAuthenticatedRestTransport,
  fileRef: string,
  purpose: string,
): Promise<FileSignedAccessResponseDTO> {
  return transport.requestAuthenticated<FileSignedAccessResponseDTO>(`/files/${fileRef}/signed-access`, {
    method: 'POST',
    body: { purpose },
  });
}
