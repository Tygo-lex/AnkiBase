import { useTranslation } from 'react-i18next';
import { Volume2 } from 'lucide-react';
import type { MakerLanguages } from '../../api';

/** Anki TTS codes offered for a deck; a deck saved with another code keeps it in the list. */
const CODES = ['zh_CN', 'zh_TW', 'zh_HK', 'ja_JP', 'ko_KR', 'en_US', 'en_GB', 'nl_NL', 'nl_BE', 'de_DE', 'fr_FR',
  'es_ES', 'it_IT', 'pt_PT', 'pt_BR', 'ru_RU', 'pl_PL', 'tr_TR', 'ar_SA', 'hi_IN', 'th_TH', 'vi_VN', 'id_ID',
  'sv_SE', 'da_DK', 'nb_NO', 'fi_FI', 'el_GR', 'cs_CZ', 'uk_UA', 'he_IL', 'la'];

function languageName(code: string, uiLang: string): string {
  try {
    const name = new Intl.DisplayNames([uiLang], { type: 'language' }).of(code.replace('_', '-'));
    if (name && name !== code.replace('_', '-')) return name.charAt(0).toUpperCase() + name.slice(1);
  } catch { /* old browser */ }
  return code;
}

/** Which language the deck's terms and definitions are spoken in (Anki's {{tts}}), or none. */
export function SpeechLanguages({ value, onChange }: { value: MakerLanguages; onChange: (v: MakerLanguages) => void }) {
  const { t, i18n } = useTranslation();
  const select = (side: keyof MakerLanguages) => {
    const current = value[side];
    const codes = current && !CODES.includes(current) ? [current, ...CODES] : CODES;
    const options = codes.map(c => ({ c, name: languageName(c, i18n.language) })).sort((a, b) => a.name.localeCompare(b.name));
    return (
      <label className="flex-1 min-w-[10rem] space-y-1">
        <span className="text-xs text-(--text-secondary)">{t(side === 'term' ? 'maker.speakTerm' : 'maker.speakDefinition')}</span>
        <select className="input w-full" value={current ?? ''} onChange={e => onChange({ ...value, [side]: e.target.value || null })}>
          <option value="">{t('maker.speakNone')}</option>
          {options.map(o => <option key={o.c} value={o.c}>{o.name}</option>)}
        </select>
      </label>
    );
  };
  return (
    <div className="card !p-3 space-y-2">
      <p className="text-sm font-semibold flex items-center gap-2"><Volume2 className="w-4 h-4 text-(--accent)" />{t('maker.speech')}</p>
      <div className="flex flex-wrap gap-3">{select('term')}{select('definition')}</div>
      <p className="text-xs text-(--text-secondary)">{t('maker.speechHint')}</p>
    </div>
  );
}
