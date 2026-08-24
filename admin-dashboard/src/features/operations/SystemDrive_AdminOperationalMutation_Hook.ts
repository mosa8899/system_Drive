import { useMutation, useQueryClient } from '@tanstack/react-query';
import type { AdminKycDecisionRequestDTO } from '@system-drive/shared';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';

/** Provides contract-shaped mutations for the first operational admin actions. */
export function useSystemDriveAdminOperationalMutations(transport: SystemDriveAuthenticatedRestTransport) {
  const queryClient = useQueryClient();
  const invalidateAdmin = () => queryClient.invalidateQueries({ queryKey: ['admin'] });
  const kycDecision = useMutation({
    mutationFn: ({ driverId, body, decision }: { driverId: string; body: AdminKycDecisionRequestDTO; decision: 'approve' | 'reject' }) =>
      transport.requestAuthenticated(`/admin/drivers/${driverId}/kyc/${decision === 'approve' ? 'final-approval' : 'reject'}`, { method: 'POST', body }),
    onSuccess: invalidateAdmin,
  });
  const assignDispute = useMutation({
    mutationFn: (disputeId: string) => transport.requestAuthenticated(`/admin/disputes/${disputeId}/assign`, { method: 'POST' }),
    onSuccess: invalidateAdmin,
  });
  return { kycDecision, assignDispute };
}
