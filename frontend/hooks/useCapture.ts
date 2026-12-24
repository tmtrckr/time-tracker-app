import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { captureApi, type CaptureState, type ModelProgress } from '../services/api/capture';
import { handleApiError, showSuccess } from '../utils/toast';
import { useTauriListen } from './useTauriListen';

const STATE = ['capture', 'state'];
const CONFIG = ['capture', 'config'];
const MODELS = ['capture', 'models'];
const PROGRESS = ['capture', 'progress'];
const TRANSCRIPTS = ['transcripts'];

export function useCaptureState() {
  const queryClient = useQueryClient();
  useTauriListen<CaptureState>('capture-state', (state) => queryClient.setQueryData(STATE, state));
  return useQuery({ queryKey: STATE, queryFn: captureApi.getState, refetchInterval: 10_000 });
}

export function useCaptureConfig() {
  return useQuery({ queryKey: CONFIG, queryFn: captureApi.getConfig });
}

export function useCaptureDevices() {
  return useQuery({ queryKey: ['capture', 'devices'], queryFn: captureApi.listDevices, staleTime: 0, refetchInterval: false });
}

/** The catalog, plus the live byte counts of running downloads. */
export function useCaptureModels() {
  const queryClient = useQueryClient();
  const models = useQuery({ queryKey: MODELS, queryFn: captureApi.listModels });
  const progress = useQuery<Record<string, ModelProgress>>({
    queryKey: PROGRESS,
    queryFn: () => queryClient.getQueryData<Record<string, ModelProgress>>(PROGRESS) ?? {},
    initialData: {},
    staleTime: Infinity,
    refetchInterval: false,
  });
  useTauriListen<ModelProgress>('capture-model-progress', (event) => {
    const known = queryClient.getQueryData<Record<string, ModelProgress>>(PROGRESS) ?? {};
    queryClient.setQueryData(PROGRESS, { ...known, [event.id]: event });
    if (event.finished || !known[event.id] || known[event.id].finished) {
      queryClient.invalidateQueries({ queryKey: MODELS });
    }
  });
  return { ...models, progress: progress.data };
}

/** A mutation that is tried once (a cancelled download must not restart) and reports its error, and its success when named. */
function useCaptureMutation<V, R>(run: (variables: V) => Promise<R>, invalidate: string[][], failure: string, success?: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: run,
    retry: false,
    onSuccess: () => {
      if (success) showSuccess(success);
    },
    onError: (error) => handleApiError(error, failure),
    onSettled: () => Promise.all(invalidate.map((queryKey) => queryClient.invalidateQueries({ queryKey }))),
  });
}

export function useCaptureActions() {
  return {
    setEnabled: useCaptureMutation(
      async ({ enabled, consent }: { enabled: boolean; consent?: boolean }) => {
        if (consent) await captureApi.acceptConsent();
        return captureApi.setEnabled(enabled);
      },
      [STATE],
      'Failed to change transcription',
    ),
    setConfig: useCaptureMutation(
      captureApi.setConfig,
      [CONFIG, STATE, MODELS, TRANSCRIPTS],
      'Failed to save transcription settings',
      'Transcription settings saved',
    ),
    selectModel: useCaptureMutation(captureApi.selectModel, [CONFIG, STATE, MODELS], 'Failed to change the model', 'Model changed'),
    downloadModel: useCaptureMutation(captureApi.downloadModel, [STATE, MODELS], 'Failed to download the model'),
    cancelDownload: useCaptureMutation(captureApi.cancelDownload, [MODELS], 'Failed to cancel the download'),
    deleteModel: useCaptureMutation(captureApi.deleteModel, [STATE, MODELS], 'Failed to delete the model', 'Model deleted successfully'),
    addCustomModel: useCaptureMutation(
      ({ name, engine, path }: { name: string; engine: string; path: string }) => captureApi.addCustomModel(name, engine, path),
      [MODELS],
      'Failed to add the model',
      'Model added',
    ),
  };
}

/** Segments that started in `[startMs, endMs)`, refreshed as new ones arrive. */
export function useTranscripts(startMs: number, endMs: number, activityId?: number) {
  const queryClient = useQueryClient();
  useTauriListen('capture-transcript', () => queryClient.invalidateQueries({ queryKey: TRANSCRIPTS }));
  return useQuery({
    queryKey: [...TRANSCRIPTS, 'list', startMs, endMs, activityId ?? null],
    queryFn: () => captureApi.getTranscripts(startMs, endMs, activityId),
  });
}

export function useTranscriptCounts(startMs: number, endMs: number) {
  return useQuery({
    queryKey: [...TRANSCRIPTS, 'counts', startMs, endMs],
    queryFn: () => captureApi.transcriptCounts(startMs, endMs),
  });
}

export function useDeleteSession() {
  return useCaptureMutation(captureApi.deleteSession, [TRANSCRIPTS], 'Failed to delete the session');
}

export function useDeleteAllTranscripts() {
  return useCaptureMutation<void, void>(captureApi.deleteAll, [TRANSCRIPTS], 'Failed to delete transcripts');
}
