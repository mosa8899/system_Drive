import { useAdminSession } from "../context/AdminSessionContext";

export default function AdminOverviewPage() {
  const { session, signOut } = useAdminSession();

  return (
    <main className="overview-shell">
      <section className="overview-card" aria-label="الصفحة الرئيسية للوحة التحكم">
        <div className="overview-topbar">
          <div>
            <div className="overview-kicker">مرحباً بك</div>
            <h1 className="overview-title">{session?.user.full_name ?? "لوحة التحكم"}</h1>
          </div>
          <button className="ghost-button" type="button" onClick={signOut}>
            تسجيل الخروج
          </button>
        </div>

        <p className="overview-copy">
          تم اعتماد الجلسة بنجاح. هذه الصفحة مصممة لاستقبال الوحدات التشغيلية اللاحقة.
        </p>

        <div className="overview-placeholder" aria-label="لوحة التحكم قيد الإعداد">
          قريباً
        </div>
      </section>
    </main>
  );
}
