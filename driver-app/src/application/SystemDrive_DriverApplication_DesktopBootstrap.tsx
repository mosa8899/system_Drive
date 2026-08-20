// Driver desktop React bootstrap and durable server-state cache provider.

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { SystemDriveDriverApplicationRoot } from './SystemDrive_DriverApplication_Root';
import '../platform/ui/SystemDrive_DriverApp_GlobalStyles.css';

const systemDriveDriverQueryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 10_000, retry: 1, refetchOnWindowFocus: true } },
});

createRoot(document.getElementById('root')!).render(
  <StrictMode><QueryClientProvider client={systemDriveDriverQueryClient}><SystemDriveDriverApplicationRoot /></QueryClientProvider></StrictMode>,
);
