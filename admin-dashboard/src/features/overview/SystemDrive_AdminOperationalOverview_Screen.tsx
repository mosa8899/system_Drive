import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDriveAdminOperationalCollectionCard } from '../operations/SystemDrive_AdminOperationalCollection_Card';
import { useSystemDriveAdminOperationalMutations } from '../operations/SystemDrive_AdminOperationalMutation_Hook';
import { useSystemDriveAdminOperationalOverview } from './SystemDrive_AdminOperationalOverview_Hook';

interface SystemDriveAdminOperationalOverviewScreenProps {
  transport: SystemDriveAuthenticatedRestTransport;
  permissionsMask: number;
  onLogout: () => void;
}

const formatDate = (value: string) => new Date(value).toLocaleString('ar-LY');

/** Presents the first Phase 15 operational slice using canonical admin DTOs. */
export function SystemDriveAdminOperationalOverviewScreen({
  transport,
  permissionsMask,
  onLogout,
}: SystemDriveAdminOperationalOverviewScreenProps) {
  const overview = useSystemDriveAdminOperationalOverview(transport);
  const mutations = useSystemDriveAdminOperationalMutations(transport);
  const firstError = overview.error instanceof Error ? overview.error : undefined;
  const askReason = (action: string) => window.prompt(`سبب ${action}`)?.trim() ?? '';
  const decideKyc = (driverId: string, decision: 'approve' | 'reject') => {
    const reason = askReason(decision === 'approve' ? 'اعتماد KYC' : 'رفض KYC');
    if (reason) void mutations.kycDecision.mutateAsync({ driverId, decision, body: { reason } });
  };
  return (
    <main className="admin-shell">
      <header className="admin-topbar">
        <div>
          <span className="admin-eyebrow">SYSTEM DRIVE / PHASE 15</span>
          <h1>مركز التشغيل والإدارة</h1>
          <p>الحقيقة التشغيلية من الخادم، مع صلاحيات القناع: {permissionsMask}</p>
        </div>
        <button className="admin-secondary-button" type="button" onClick={onLogout}>تسجيل الخروج</button>
      </header>

      {firstError && <div className="admin-banner admin-error">بعض أقسام الإدارة مرفوضة أو غير متاحة لهذا الحساب. القرار النهائي للخادم.</div>}
      <div className="admin-toolbar">
        <div><strong>لقطة تشغيلية</strong><span>تحديث تلقائي عبر TanStack Query</span></div>
        <button type="button" onClick={() => void overview.refetch()} disabled={overview.isPending}>تحديث الآن</button>
      </div>

      <section className="admin-grid" aria-label="الأقسام التشغيلية">
        <SystemDriveAdminOperationalCollectionCard
          title="مراجعة KYC"
          description="السائقون بانتظار القرار النهائي"
          items={overview.data.kycQueue}
          isPending={overview.isPending}
          error={firstError}
          emptyLabel="لا توجد طلبات قيد المراجعة"
          renderItem={(driver) => <article className="admin-row" key={driver.id}><strong>{driver.full_name}</strong><span>{driver.vehicle_type_id} · {driver.kyc_state}</span><div className="admin-row-actions"><button type="button" onClick={() => decideKyc(driver.id, 'approve')} disabled={mutations.kycDecision.isPending}>اعتماد</button><button className="admin-danger-button" type="button" onClick={() => decideKyc(driver.id, 'reject')} disabled={mutations.kycDecision.isPending}>رفض</button></div></article>}
        />
        <SystemDriveAdminOperationalCollectionCard
          title="النزاعات"
          description="حالات Direct P2P التي تتطلب معالجة"
          items={overview.data.disputes}
          isPending={overview.isPending}
          error={firstError}
          emptyLabel="لا توجد نزاعات مسجلة"
          renderItem={(dispute) => <article className="admin-row" key={dispute.id}><strong>{dispute.trip_id}</strong><span>{dispute.status} · {formatDate(dispute.created_at)}</span>{dispute.status === 'open' && <div className="admin-row-actions"><button type="button" onClick={() => void mutations.assignDispute.mutateAsync(dispute.id)} disabled={mutations.assignDispute.isPending}>تعيين لي</button></div>}</article>}
        />
        <SystemDriveAdminOperationalCollectionCard
          title="المدفوعات المباشرة"
          description="سجل الرؤية دون حيازة أموال المنصة"
          items={overview.data.directPayments}
          isPending={overview.isPending}
          error={firstError}
          emptyLabel="لا توجد إقرارات دفع"
          renderItem={(payment) => <article className="admin-row" key={payment.id}><strong>{payment.trip_id}</strong><span>{payment.settlement_method} · {payment.payment_state}</span></article>}
        />
        <SystemDriveAdminOperationalCollectionCard
          title="خطط الاشتراك"
          description="كتالوج الأسعار حسب التصنيف"
          items={overview.data.subscriptionPlans}
          isPending={overview.isPending}
          error={firstError}
          emptyLabel="لا توجد خطط"
          renderItem={(plan) => <article className="admin-row" key={plan.id}><strong>{plan.code}</strong><span>{plan.gender} · {plan.duration} · {plan.price.amount} {plan.price.currency}</span></article>}
        />
        <SystemDriveAdminOperationalCollectionCard
          title="الإعدادات"
          description="قيم masked فقط؛ الأسرار لا تُكشف"
          items={overview.data.settings}
          isPending={overview.isPending}
          error={firstError}
          emptyLabel="لا توجد إعدادات"
          renderItem={(setting) => <article className="admin-row" key={setting.key}><strong>{setting.key}</strong><span>{setting.is_secret ? '••••••••' : setting.masked_value}</span></article>}
        />
        <SystemDriveAdminOperationalCollectionCard
          title="سياسات الاستراحة"
          description="حدود التشغيل التي تحكم الطوابير"
          items={overview.data.breakPolicies}
          isPending={overview.isPending}
          error={firstError}
          emptyLabel="لا توجد سياسات نشطة"
          renderItem={(policy) => <article className="admin-row" key={policy.id}><strong>{policy.break_kind}</strong><span>{policy.default_duration_minutes} دقيقة · حد {policy.max_duration_minutes}</span></article>}
        />
      </section>
    </main>
  );
}
