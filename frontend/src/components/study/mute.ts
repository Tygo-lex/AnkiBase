import { useSyncExternalStore } from 'react';

/** Muted: cards and the Quizlet modes don't play sound or speech by themselves (a tap on ▶
 *  still does). Per device, kept between visits. */
const KEY = 'ankibase.muted';
const listeners = new Set<() => void>();

export function isMuted(): boolean {
  try { return localStorage.getItem(KEY) === '1'; } catch { return false; }
}

export function setMuted(muted: boolean) {
  try { localStorage.setItem(KEY, muted ? '1' : '0'); } catch { /* private window */ }
  listeners.forEach(l => l());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function useMuted(): boolean {
  return useSyncExternalStore(subscribe, isMuted, () => false);
}
