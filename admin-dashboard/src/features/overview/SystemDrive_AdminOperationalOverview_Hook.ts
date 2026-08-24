import { useQueries } from '@tanstack/react-query';
import type {
  AdminBreakPolicyDTO,
  AdminDirectPaymentDTO,
  AdminDisputeTicketDTO,
  AdminSettingsItemDTO,
  AdminSubscriptionPlanDTO,
  DriverProfileDTO,
} from '@system-drive/shared';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';

export interface SystemDriveAdminOperationalOverviewData {
  kycQueue: DriverProfileDTO[];
  disputes: AdminDisputeTicketDTO[];
  directPayments: AdminDirectPaymentDTO[];
  subscriptionPlans: AdminSubscriptionPlanDTO[];
  settings: AdminSettingsItemDTO[];
  breakPolicies: AdminBreakPolicyDTO[];
}

/** Reads the fixed, already-implemented admin collections in parallel. */
export function useSystemDriveAdminOperationalOverview(
  transport: SystemDriveAuthenticatedRestTransport,
) {
  const queries = useQueries({
    queries: [
      { queryKey: ['admin', 'kyc-review-queue'], queryFn: () => transport.requestAuthenticated<DriverProfileDTO[]>('/admin/kyc/review-queue') },
      { queryKey: ['admin', 'disputes'], queryFn: () => transport.requestAuthenticated<AdminDisputeTicketDTO[]>('/admin/disputes') },
      { queryKey: ['admin', 'direct-payments'], queryFn: () => transport.requestAuthenticated<AdminDirectPaymentDTO[]>('/admin/direct-payments') },
      { queryKey: ['admin', 'subscription-plans'], queryFn: () => transport.requestAuthenticated<AdminSubscriptionPlanDTO[]>('/admin/subscription-plans') },
      { queryKey: ['admin', 'settings'], queryFn: () => transport.requestAuthenticated<AdminSettingsItemDTO[]>('/admin/settings') },
      { queryKey: ['admin', 'break-policies'], queryFn: () => transport.requestAuthenticated<AdminBreakPolicyDTO[]>('/admin/break-policies') },
    ],
  });

  const [kycQueue, disputes, directPayments, subscriptionPlans, settings, breakPolicies] = queries;
  return {
    data: {
      kycQueue: kycQueue.data ?? [],
      disputes: disputes.data ?? [],
      directPayments: directPayments.data ?? [],
      subscriptionPlans: subscriptionPlans.data ?? [],
      settings: settings.data ?? [],
      breakPolicies: breakPolicies.data ?? [],
    } satisfies SystemDriveAdminOperationalOverviewData,
    isPending: queries.some((query) => query.isPending),
    error: queries.find((query) => query.error)?.error,
    refetch: () => Promise.all(queries.map((query) => query.refetch())),
  };
}
