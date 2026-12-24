import { useEffect, useRef } from 'react';
import { listen } from '@tauri-apps/api/event';
import { isTauriAvailable } from '../utils/tauri';

/** Subscribes to one backend event for as long as the component is mounted. */
export function useTauriListen<T>(event: string, handler: (payload: T) => void) {
  const latest = useRef(handler);
  latest.current = handler;

  useEffect(() => {
    if (!isTauriAvailable()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listen<T>(event, (e) => latest.current(e.payload)).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [event]);
}
