// تعليمات: مخزن مؤقت لعينات GPS أثناء انقطاع الشبكة القصير.
// يدار بـ Zustand ويبقى في RAM فقط؛ بعد reconnect ترسل العينات مرتبطة زمنيًا عبر batch endpoint.

import { create } from 'zustand';
import type { DriverLocationUpdateRequestDTO } from '@system-drive/shared';

interface SystemDriveDriverLocationBufferState {
  samples: DriverLocationUpdateRequestDTO[];
  /** يضيف عينة؛ يحد 200 عينة لمنع تضخم الذاكرة. */
  push: (sample: DriverLocationUpdateRequestDTO) => void;
  /** يستبدل كامل المخزن بعد إرسال batch ناجح. */
  clear: () => void;
  /** يضبط المخزن كاملًا (لإعادة البناء بعد restart). */
  setSamples: (samples: DriverLocationUpdateRequestDTO[]) => void;
}

/**
 * Buffer in-memory لعينات GPS التي لم ترسل بعد.
 * لا يُستخدم كـ source of truth؛ الحقيقة الدائمة هي location_snapshots في الخادم.
 */
export const SystemDrive_useDriverLocationBufferStore = create<SystemDriveDriverLocationBufferState>((set) => ({
  samples: [],
  push: (sample) => set((state) => {
    const next = [...state.samples, sample].sort((a, b) => new Date(a.recorded_at).getTime() - new Date(b.recorded_at).getTime());
    const trimmed = next.length > 200 ? next.slice(-200) : next;
    return { samples: trimmed };
  }),
  clear: () => set({ samples: [] }),
  setSamples: (samples) => set({ samples }),
}));
