// Desktop React bootstrap; visual tokens are loaded before any customer screen renders.

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { SystemDriveCustomerApplicationRoot } from './SystemDrive_CustomerApplication_Root';
import '../platform/ui/SystemDrive_CustomerApp_GlobalStyles.css';

const systemDriveCustomerQueryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 15_000, retry: 1, refetchOnWindowFocus: true } },
});

createRoot(document.getElementById('root')!).render(
  <StrictMode><QueryClientProvider client={systemDriveCustomerQueryClient}><SystemDriveCustomerApplicationRoot /></QueryClientProvider></StrictMode>,
);
