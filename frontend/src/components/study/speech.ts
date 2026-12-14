/** Anki's {{tts lang:Field}}: spoken by the device's own voices (Web Speech API, also in the
 *  iPhone app's web view). Anki writes languages as zh_CN; the browser wants zh-CN. */
export interface TtsTag { text: string; lang: string; voices?: string[]; speed?: number }

export const canSpeak = typeof window !== 'undefined' && 'speechSynthesis' in window;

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
