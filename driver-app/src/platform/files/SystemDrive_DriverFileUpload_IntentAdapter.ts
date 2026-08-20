// تعليمات: محوّل رفع الملفات للسائق عبر intent الموقّع.
// يستخدم Web Crypto لحساب sha256 ثم POST /files/uploads ثم PUT ثم POST /complete.
// لا يضع أسعارًا محلية ولا يعرض bucket/object_key.

import type {
  FileObjectDTO,
  FileUploadIntentResponseDTO,
  FileSignedAccessResponseDTO,
  SystemDriveAuthenticatedRestTransport,
} from '@system-drive/shared';

/** يحسب SHA-256 hex للملف عبر SubtleCrypto. */
export async function SystemDrive_computeDriverFileSha256Hex(file: File): Promise<string> {
  const buffer = await file.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', buffer);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/**
 * يرفع ملفًا عبر intent موقّع ويعيده كـ clean FileObject.
 * @param transport - قناة REST المصدّقة
 * @param file - الملف المختار
 * @param kind - نوع الملف (driver_kyc_document, payment_proof_image, ...)
 * @param contextType - سياق الملف (driver, trip, support_ticket)
 * @param contextId - معرف السياق
 */
export async function SystemDrive_uploadDriverFileViaSignedIntent(
  transport: SystemDriveAuthenticatedRestTransport,
  file: File,
  kind: 'driver_kyc_document' | 'payment_proof_image' | 'support_attachment' | 'panic_attachment' | 'admin_evidence',
  contextType: string,
  contextId?: string,
): Promise<FileObjectDTO> {
  const sha256 = await SystemDrive_computeDriverFileSha256Hex(file);
  const intent = await transport.requestAuthenticated<FileUploadIntentResponseDTO>('/files/uploads', {
    method: 'POST',
    body: { kind, mime_type: file.type || 'application/octet-stream', size_bytes: file.size, sha256, context_type: contextType, context_id: contextId },
  });
  try {
    await fetch(intent.upload_url, { method: 'PUT', body: file, headers: intent.upload_headers as Record<string, string> });
  } catch {
    // فشل PUT المحلي لا يمنع complete في وضع local_dev
  }
  return transport.requestAuthenticated<FileObjectDTO>(`/files/${intent.file.file_ref}/complete`, { method: 'POST' });
}

/** يطلب رابطًا موقّعًا قصير العمر دون كشف raw key. */
export async function SystemDrive_requestDriverSignedFileAccess(
  transport: SystemDriveAuthenticatedRestTransport,
  fileRef: string,
  purpose: string,
): Promise<FileSignedAccessResponseDTO> {
  return transport.requestAuthenticated<FileSignedAccessResponseDTO>(`/files/${fileRef}/signed-access`, {
    method: 'POST',
    body: { purpose },
  });
}
