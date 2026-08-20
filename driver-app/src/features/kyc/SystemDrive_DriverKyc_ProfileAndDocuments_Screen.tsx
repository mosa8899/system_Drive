// تعليمات: شاشة ملف السائق وKYC — تعرض البيانات، تسمح بتحديث الملف، رفع 8 أنواع وثائق عبر intent، وإرسال المراجعة.
// لا تعيد حساب التسعير محليًا ولا تقرر الأهلية؛ الخادم يطبق سياسة documents_pending/under_review/approved.

import { FormEvent, useState } from 'react';
import type { SystemDriveAuthenticatedRestTransport } from '@system-drive/shared';
import { SystemDrive_useDriverKyc } from './SystemDrive_DriverKyc_ProfileAndDocuments_Hook';

const REQUIRED_TYPES = ['national_id', 'driver_license', 'vehicle_registration', 'vehicle_insurance', 'vehicle_inspection', 'criminal_record_certificate', 'profile_photo', 'vehicle_photo'] as const;

export interface SystemDriveDriverKycProfileAndDocumentsScreenProperties {
  transport: SystemDriveAuthenticatedRestTransport;
}

/**
 * يعرض ملف السائق وحلقة KYC كاملة.
 */
export function SystemDriveDriverKycProfileAndDocumentsScreen(properties: SystemDriveDriverKycProfileAndDocumentsScreenProperties) {
  const { profileQuery, documentsQuery, updateProfile, uploadDocument, submitKyc } = SystemDrive_useDriverKyc(properties.transport);
  const [fullName, setFullName] = useState('');
  const [selectedType, setSelectedType] = useState<string>(REQUIRED_TYPES[0]);
  const [file, setFile] = useState<File | undefined>();

  const submitProfile = (event: FormEvent) => {
    event.preventDefault();
    if (!fullName.trim()) return;
    updateProfile.mutate({ full_name: fullName.trim() });
  };

  const submitDocument = async (event: FormEvent) => {
    event.preventDefault();
    if (!file) return;
    await uploadDocument.mutateAsync({ document_type: selectedType, file });
    setFile(undefined);
  };

  if (profileQuery.isLoading) return <section className="system-drive-panel"><p>تحميل الملف…</p></section>;
  if (profileQuery.isError) return <section className="system-drive-panel"><p role="alert">تعذر تحميل الملف.</p></section>;
  const profile = profileQuery.data;
  if (!profile) return <section className="system-drive-panel"><p>لا يوجد ملف.</p></section>;

  const docs = documentsQuery.data ?? [];
  const haveAll = REQUIRED_TYPES.every((t) => docs.some((d) => d.document_type === t));

  return <main className="system-drive-page">
    <section className="system-drive-panel">
      <h1>ملفي وKYC</h1>
      <p>الحالة: {profile.kyc_state} · التواجد: {profile.driver_state}</p>
      <p>المركبة: {profile.vehicle_brand} {profile.vehicle_model} · {profile.vehicle_plate_number}</p>
      {profile.final_approved_at && <p>تمت الموافقة النهائية: {new Date(profile.final_approved_at).toLocaleString('ar-LY')}</p>}
      <form onSubmit={submitProfile} className="system-drive-form">
        <label>الاسم الكامل<input value={fullName} placeholder={profile.full_name} onChange={(e) => setFullName(e.target.value)} /></label>
        <button disabled={updateProfile.isPending || !fullName.trim()}>تحديث الملف</button>
        {updateProfile.error && <p role="alert">رفض الخادم التحديث.</p>}
      </form>
    </section>

    <section className="system-drive-panel">
      <h2>الوثائق المطلوبة (8 أنواع)</h2>
      <ul>
        {REQUIRED_TYPES.map((t) => {
          const doc = docs.find((d) => d.document_type === t);
          return <li key={t}>{t}: {doc ? `${doc.status} · ${doc.file_ref.slice(0, 12)}…` : 'غير مرفوع'}</li>;
        })}
      </ul>
      <form onSubmit={submitDocument} className="system-drive-form">
        <label>نوع الوثيقة<select value={selectedType} onChange={(e) => setSelectedType(e.target.value)}>{REQUIRED_TYPES.map((t) => <option key={t} value={t}>{t}</option>)}</select></label>
        <label>الملف<input type="file" accept="image/*,application/pdf" onChange={(e) => setFile(e.target.files?.[0])} required /></label>
        <button disabled={uploadDocument.isPending || !file}>رفع الوثيقة عبر intent موقّع</button>
        {uploadDocument.error && <p role="alert">فشل الرفع؛ تأكد من أن الملف صورة/PDF وأعد المحاولة.</p>}
      </form>
      <button onClick={() => submitKyc.mutate()} disabled={!haveAll || submitKyc.isPending || profile.kyc_state === 'under_review' || profile.kyc_state === 'approved'}>إرسال للمراجعة</button>
      {!haveAll && <p role="status">يجب رفع وثيقة واحدة سارية لكل نوع قبل الإرسال.</p>}
      {submitKyc.error && <p role="alert">رفض الخادم الإرسال؛ قد تكون وثائق ناقصة أو منتهية.</p>}
      {submitKyc.isSuccess && <p role="status">تم الإرسال؛ سيراجعها المشرف.</p>}
    </section>
  </main>;
}
