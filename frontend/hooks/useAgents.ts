import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { agentsApi } from '../services/api/agents';
import { handleApiError, showError, showSuccess } from '../utils/toast';

const CONFIG = ['agents', 'config'];

export function useAgentsConfig() {
  return useQuery({ queryKey: CONFIG, queryFn: agentsApi.getConfig });
}

export function useAgentsSetup() {
  return useQuery({ queryKey: ['agents', 'setup'], queryFn: agentsApi.setupInfo });
}

export function useAgentsAudit(limit: number) {
  return useQuery({ queryKey: ['agents', 'audit', limit], queryFn: () => agentsApi.getAudit(limit), refetchInterval: 10_000 });
}

export function useAgentsActions() {
  const queryClient = useQueryClient();
  const setConfig = useMutation({
    mutationFn: agentsApi.setConfig,
    retry: false,
    onSuccess: (config) => {
      queryClient.setQueryData(CONFIG, config);
      showSuccess('Agent settings saved');
    },
    onError: (error) => handleApiError(error, 'Failed to save agent settings'),
  });
  const rotateToken = useMutation({
    mutationFn: agentsApi.rotateToken,
    retry: false,
    onSuccess: () => showSuccess('Token rotated'),
    onError: (error) => handleApiError(error, 'Failed to rotate the token'),
  });
  const testConnection = useMutation({
    mutationFn: agentsApi.testConnection,
    retry: false,
    onSuccess: ({ ok, message }) => (ok ? showSuccess(message) : showError(message)),
    onError: (error) => handleApiError(error, 'Failed to test the connection'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['agents', 'audit'] }),
  });
  return { setConfig, rotateToken, testConnection };
}
