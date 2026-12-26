import { createContext, useContext, useEffect } from 'react';
import { canSpeak, speak, stopSpeaking } from '../study/speech';
import { stripHtml } from './shared';
import { isMuted } from '../study/mute';

/** The TTS languages of an Anki deck's terms and definitions (from its note type's {{tts}}),
 *  so the Quizlet modes can say them too. Null: that side isn't spoken. */
export interface SpeechLangs { term: string | null; definition: string | null }
export const SpeechContext = createContext<SpeechLangs>({ term: null, definition: null });

/** The side a text belongs to: the prompt of a question answered with `answerSide` is the other one. */
export const promptSide = (answerSide: 'term' | 'definition') => (answerSide === 'definition' ? 'term' : 'definition');

export function say(html: string, lang: string) {
  speak({ text: stripHtml(html), lang }, () => {});
}

/** Says `html` once whenever it changes (a new question), if its side has a language. */
export function useAutoSpeak(html: string, side: 'term' | 'definition', enabled = true) {
  const lang = useContext(SpeechContext)[side];
  useEffect(() => {
    if (!enabled || !lang || !canSpeak || !html || isMuted()) return;
    say(html, lang);
    return () => stopSpeaking();
  }, [html, lang, enabled]);
}
