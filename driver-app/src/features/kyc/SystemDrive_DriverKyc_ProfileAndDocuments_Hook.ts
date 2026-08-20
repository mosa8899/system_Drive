// تعليمات: Hook لسحب ملف السائق ووثائقه، ورفع Doc عبر intent موقّع، وإرسال KYC.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { DriverDocumentDTO, DriverProfileDTO, SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_uploadDriverFileViaSignedIntent } from '../../platform/files/SystemDrive_DriverFileUpload_IntentAdapter';

/**
 * يدير دورة KYC للسائق.
 * @param transport - قناة REST المصدّقة
 */
export function SystemDrive_useDriverKyc(transport: SystemDriveAuthenticatedRestTransport) {
  const queryClient = useQueryClient();

  const profileQuery = useQuery({
    queryKey: ['driver', 'profile'],
    queryFn: () => transport.requestAuthenticated<DriverProfileDTO>('/driver/profile'),
  });

  const documentsQuery = useQuery({
    queryKey: ['driver', 'documents'],
    queryFn: () => transport.requestAuthenticated<DriverDocumentDTO[]>('/driver/documents'),
  });

  const updateProfile = useMutation({
    mutationFn: (body: Record<string, unknown>) => transport.requestAuthenticated<DriverProfileDTO>('/driver/profile', { method: 'PATCH', body }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ['driver', 'profile'] }),
  });

  const uploadDocument = useMutation({
    /**
     * يرفع الملف عبر intent ثم يربطه كوثيقة.
     * @param input - نوع الوثيقة والملف
     */
    mutationFn: async (input: { document_type: string; file: File; issued_at?: string; expires_at?: string }) => {
      const fileObject = await SystemDrive_uploadDriverFileViaSignedIntent(transport, input.file, 'driver_kyc_document', 'driver', profileQuery.data?.id);
      return transport.requestAuthenticated<DriverDocumentDTO>('/driver/documents', {
        method: 'POST',
        body: { document_type: input.document_type, file_ref: fileObject.file_ref, issued_at: input.issued_at, expires_at: input.expires_at },
      });
    },
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ['driver', 'documents'] }),
  });

  const submitKyc = useMutation({
    mutationFn: () => transport.requestAuthenticated('/driver/kyc/submit', { method: 'POST', body: {} }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['driver', 'profile'] });
      void queryClient.invalidateQueries({ queryKey: ['driver', 'documents'] });
    },
  });

  return { profileQuery, documentsQuery, updateProfile, uploadDocument, submitKyc };
}
