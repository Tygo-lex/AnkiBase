import { isIOS, post } from '../../native';

/** Anki's {{tts lang:Field}}: spoken by the device's own voices. In the iPhone app by iOS
 *  itself (Speech.swift: the web view's speech is silent on silent mode and before a tap),
 *  elsewhere by the Web Speech API. Anki writes languages as zh_CN; the browser wants zh-CN. */
export interface TtsTag { text: string; lang: string; voices?: string[]; speed?: number }

export const canSpeak = isIOS || (typeof window !== 'undefined' && 'speechSynthesis' in window);

let nextId = 0;

function speakNative(tag: TtsTag, done: () => void): () => void {
  const id = String(++nextId);
  let finished = false;
  const onDone = (e: Event) => {
    if ((e as CustomEvent<{ id: string }>).detail?.id !== id) return;
    window.removeEventListener('ankibase-speech-done', onDone);
    if (!finished) { finished = true; done(); }
  };
  window.addEventListener('ankibase-speech-done', onDone);
  post({ type: 'speak', id, text: tag.text, lang: tag.lang, voices: tag.voices ?? [], speed: tag.speed ?? 0 });
  return () => {
    finished = true;
    window.removeEventListener('ankibase-speech-done', onDone);
    post({ type: 'speak-stop', id });
  };
}

/** Stops whatever is being said. */
export function stopSpeaking() {
  if (isIOS) post({ type: 'speak-stop' });
  else if (typeof window !== 'undefined' && 'speechSynthesis' in window) window.speechSynthesis.cancel();
}

function pickVoice(lang: string, names: string[] = []): SpeechSynthesisVoice | undefined {
  const voices = window.speechSynthesis.getVoices();
  const wanted = lang.toLowerCase();
  const base = wanted.split('-')[0];
  return voices.find(v => names.includes(v.name))
    ?? voices.find(v => v.lang.toLowerCase().replace('_', '-') === wanted)
    ?? voices.find(v => v.lang.toLowerCase().startsWith(base));
}

/** Speaks one tag; `done` runs when it ends or can't be spoken. Returns a stop function. */
export function speak(tag: TtsTag, done: () => void): () => void {
  if (!canSpeak || !tag.text.trim()) { done(); return () => {}; }
  if (isIOS) return speakNative(tag, done);
  const lang = tag.lang.replace('_', '-');
  const u = new SpeechSynthesisUtterance(tag.text);
  u.lang = lang;
  const voice = pickVoice(lang, tag.voices);
  if (voice) u.voice = voice;
  if (tag.speed && tag.speed > 0) u.rate = Math.min(Math.max(tag.speed, 0.5), 2);
  let finished = false;
  const finish = () => { if (!finished) { finished = true; done(); } };
  u.onend = finish;
  u.onerror = finish;
  window.speechSynthesis.cancel();
  window.speechSynthesis.speak(u);
  return () => { finished = true; window.speechSynthesis.cancel(); };
}
