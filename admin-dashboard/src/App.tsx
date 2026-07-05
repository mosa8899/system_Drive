import type { ReactNode } from "react";
import { Navigate, HashRouter, Route, Routes } from "react-router-dom";
import { AdminSessionProvider, useAdminSession } from "./context/AdminSessionContext";
import LoginPage from "./pages/AdminLoginPage";
import OverviewPage from "./pages/AdminOverviewPage";

function ProtectedRoute({ children }: { children: ReactNode }) {
  const { phase, session } = useAdminSession();

  if (phase === "bootstrapping") {
    return (
      <main className="boot-screen" aria-label="جارٍ استعادة الجلسة">
        <div className="boot-card">
          <div className="boot-kicker">لوحة التحكم</div>
          <div className="boot-title">جارٍ التحقق من الجلسة</div>
        </div>
      </main>
    );
  }

  if (!session) {
    return <Navigate to="/login" replace />;
  }

  return <>{children}</>;
}

export default function App() {
  return (
    <AdminSessionProvider>
      <HashRouter>
        <Routes>
          <Route path="/" element={<Navigate to="/login" replace />} />
          <Route path="/login" element={<LoginPage />} />
          <Route
            path="/overview"
            element={
              <ProtectedRoute>
                <OverviewPage />
              </ProtectedRoute>
            }
          />
          <Route path="*" element={<Navigate to="/login" replace />} />
        </Routes>
      </HashRouter>
    </AdminSessionProvider>
  );
}
