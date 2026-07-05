import { useState, type FormEvent } from "react";
import { Navigate } from "react-router-dom";
import { useAdminSession, isBackendAuthError } from "../context/AdminSessionContext";

const DEFAULT_EMAIL = "mosamosamosa977@gmail.com";

export default function AdminLoginPage() {
  const { phase, session, signIn } = useAdminSession();
  const [email, setEmail] = useState(DEFAULT_EMAIL);
  const [password, setPassword] = useState("");
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [helperMessage, setHelperMessage] = useState<string>(
    "استخدم حساب super_admin المعتمد للوصول إلى لوحة الإدارة."
  );

  if (phase === "signed_in" && session) {
    return <Navigate to="/overview" replace />;
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setErrorMessage(null);
    setHelperMessage("جارٍ التحقق من بيانات الاعتماد...");

    try {
      await signIn({
        email,
        password,
      });
    } catch (error) {
      if (isBackendAuthError(error)) {
        setErrorMessage(error.message);
      } else {
        setErrorMessage("تعذر الوصول إلى واجهة المصادقة الخلفية.");
      }
      setHelperMessage("أعد المحاولة بعد التحقق من البريد وكلمة المرور.");
    }
  }

  const isBusy = phase === "bootstrapping" || phase === "signing_in";

  return (
    <main className="auth-shell">
      <section className="auth-card" aria-label="تسجيل دخول الإدارة">
        <div className="brand-chip">لوحة تحكم الإدارة</div>
        <h1 className="brand-title">تسجيل الدخول</h1>
        <p className="brand-copy">
          مدخل الإدارة محمي ويعتمد جلسة JWT محفوظة محلياً داخل Stronghold.
        </p>

        <form className="auth-form" onSubmit={handleSubmit}>
          <label className="field">
            <span className="field-label">البريد الإلكتروني</span>
            <input
              className="field-input"
              type="email"
              autoComplete="email"
              inputMode="email"
              value={email}
              onChange={(event) => setEmail(event.target.value)}
              placeholder="mosamosamosa977@gmail.com"
              required
            />
          </label>

          <label className="field">
            <span className="field-label">كلمة المرور</span>
            <input
              className="field-input"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              placeholder="••••••••••••"
              required
            />
          </label>

          {errorMessage ? (
            <div className="status-banner status-banner--error" role="alert">
              {errorMessage}
            </div>
          ) : (
            <div className="status-banner status-banner--info" aria-live="polite">
              {helperMessage}
            </div>
          )}

          <button className="submit-button" type="submit" disabled={isBusy}>
            {isBusy ? "جارٍ التحقق..." : "تسجيل الدخول"}
          </button>
        </form>

        <p className="small-note">
          الحساب الأولي الجاهز هو حساب المشرف الأعلى مع صلاحية super_admin.
        </p>
      </section>
    </main>
  );
}
