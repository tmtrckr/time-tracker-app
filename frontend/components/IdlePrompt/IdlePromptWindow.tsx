import React, { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/tauri';
import { appWindow } from '@tauri-apps/api/window';
import IdlePrompt from './IdlePrompt';

interface PromptState {
  current: { started_at: number; duration_seconds: number };
  waiting: number;
}

/** Root of the idle prompt window. The backend owns the queue and closes the window when it is empty. */
const IdlePromptWindow: React.FC = () => {
  const [prompt, setPrompt] = useState<PromptState | null>(null);
  const firstShown = useRef<number>();
  const saving = useRef(false);
  const byKeyboard = useRef(false);
  const startedAt = prompt?.current.started_at;
  firstShown.current ??= startedAt;

  // Subscribe, then read: an event that arrives in between is newer than the answer.
  useEffect(() => {
    let disposed = false;
    const unlisten = listen<PromptState>('idle-prompt-changed', ({ payload }) => setPrompt(payload));
    unlisten
      .then(() => invoke<PromptState | null>('idle_prompt_state'))
      .then((state) => {
        if (!disposed) setPrompt((newer) => newer ?? state);
      })
      .catch((error) => console.error('Failed to read the idle prompt:', error));
    return () => {
      disposed = true;
      unlisten.then((stop) => stop());
    };
  }, []);

  // The window is created hidden; showing it does not take focus.
  const ready = prompt !== null;
  useEffect(() => {
    if (ready) appWindow.show().catch((error) => console.error('Failed to show the idle prompt:', error));
  }, [ready]);

  const skip = () => {
    if (saving.current || startedAt === undefined) return;
    invoke('idle_prompt_skip', { startedAt }).catch((error) => console.error('Failed to skip:', error));
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      byKeyboard.current = true;
      if (event.isComposing) return;
      // A held key must not answer the next prompt too.
      if (event.repeat && (event.key === 'Enter' || event.key === 'Escape')) {
        event.preventDefault();
      } else if (event.key === 'Escape' || (event.metaKey && event.key.toLowerCase() === 'w')) {
        event.preventDefault();
        skip();
      }
    };
    const onPointerDown = () => {
      byKeyboard.current = false;
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('pointerdown', onPointerDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('pointerdown', onPointerDown);
    };
  });

  if (!prompt) return null;
  const advanced = startedAt !== firstShown.current;

  return (
    <IdlePrompt
      startedAt={prompt.current.started_at}
      durationSeconds={prompt.current.duration_seconds}
      waiting={prompt.waiting}
      advanced={advanced}
      focusFirst={advanced && byKeyboard.current}
      onSave={async (categoryId, comment) => {
        saving.current = true;
        try {
          await invoke('idle_prompt_save', { startedAt, categoryId, comment: comment ?? null });
        } finally {
          saving.current = false;
        }
      }}
      onSkip={skip}
      onOpenSettings={() => {
        invoke('idle_prompt_open_settings', { startedAt }).catch((error) =>
          console.error('Failed to open settings:', error),
        );
      }}
    />
  );
};

export default IdlePromptWindow;
