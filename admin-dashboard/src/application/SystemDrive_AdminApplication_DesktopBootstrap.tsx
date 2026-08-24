import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { SystemDriveAdminApplicationRoot } from './SystemDrive_AdminApplication_Root';
import '../platform/ui/SystemDrive_AdminDashboard_GlobalStyles.css';

const systemDriveAdminQueryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 15_000, retry: 1, refetchOnWindowFocus: true } },
});

createRoot(document.getElementById('root')!).render(
  <StrictMode><QueryClientProvider client={systemDriveAdminQueryClient}><SystemDriveAdminApplicationRoot /></QueryClientProvider></StrictMode>,
);
