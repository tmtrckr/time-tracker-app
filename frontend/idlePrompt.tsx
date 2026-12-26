import React from 'react';
import ReactDOM from 'react-dom/client';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import IdlePromptWindow from './components/IdlePrompt/IdlePromptWindow';
import { ErrorBoundary } from './components/Common/ErrorBoundary';
import './index.css';

// The theme is frontend-only state, persisted by the main window. Read it, never write it: a write from here would
// replace the main window's storage with stale state.
const applyTheme = () => {
  const stored = localStorage.getItem('timetracker-storage');
  const darkMode: unknown = stored ? JSON.parse(stored).state?.settings?.darkMode : false;
  document.documentElement.classList.toggle('dark', darkMode === true);
};
applyTheme();
window.addEventListener('storage', applyTheme);

const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: 1, refetchOnWindowFocus: false } },
});

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ErrorBoundary>
      <QueryClientProvider client={queryClient}>
        <IdlePromptWindow />
      </QueryClientProvider>
    </ErrorBoundary>
  </React.StrictMode>,
);
