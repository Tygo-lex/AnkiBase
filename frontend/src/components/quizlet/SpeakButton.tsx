import { useContext, type MouseEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Volume2 } from 'lucide-react';
import { canSpeak } from '../study/speech';
import { SpeechContext, say } from './speechContext';

/** A speaker button for a term or definition; nothing when that side has no language. */
export function SpeakButton({ html, side, className = '' }: { html: string; side: 'term' | 'definition'; className?: string }) {
  const { t } = useTranslation();
  const lang = useContext(SpeechContext)[side];
  if (!lang || !canSpeak) return null;
  const onClick = (e: MouseEvent) => { e.stopPropagation(); say(html, lang); };
  return (
    <button type="button" onClick={onClick} className={`icon-btn shrink-0 ${className}`} aria-label={t('study.playAudio')} title={t('study.playAudio')}>
      <Volume2 className="w-5 h-5" />
    </button>
  );
}
