import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Toggle } from '../quizlet/ui';
import { keepAudioAwakeEnabled, setKeepAudioAwake } from '../../audioKeeper';
import { ankiStudy } from '../../api';
import { CARD_SCALES, cardScale, setCardScale } from '../study/cardScale';

/** Settings → Studying: options for this device while reviewing cards. */
export function StudyingSection() {
  const { t } = useTranslation();
  const [awake, setAwake] = useState(keepAudioAwakeEnabled);
  const [quizletOnAnki, setQuizletOnAnki] = useState(true);
  const [scale, setScale] = useState(cardScale);
  useEffect(() => { ankiStudy.enabled().then(r => setQuizletOnAnki(r.enabled)).catch(() => {}); }, []);

  return (
    <section className="card space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="font-semibold">{t('studying.cardScale.title')}</h3>
          <p className="text-xs text-(--text-secondary) mt-0.5">{t('studying.cardScale.description')}</p>
        </div>
        <div className="flex rounded-lg bg-(--bg-tertiary) p-1 text-sm">
          {CARD_SCALES.map(s => (
            <button key={s} onClick={() => { setCardScale(s); setScale(s); }}
              className={`min-w-11 h-9 px-2 rounded-md transition-colors ${scale === s ? 'bg-(--accent) text-white' : 'text-(--text-secondary)'}`}>
              <span style={{ fontSize: `${0.7 + (s - 1) * 0.9}rem` }}>A</span>
            </button>
          ))}
        </div>
      </div>
      <div className="flex items-center justify-between gap-4">
        <div>
          <h3 className="font-semibold">{t('studying.keepAudioAwake.title')}</h3>
          <p className="text-xs text-(--text-secondary) mt-0.5">{t('studying.keepAudioAwake.description')}</p>
        </div>
        <Toggle on={awake} onChange={on => { setKeepAudioAwake(on); setAwake(on); }} />
      </div>
      <div className="flex items-center justify-between gap-4">
        <div>
          <h3 className="font-semibold">{t('studying.quizletOnAnki.title')}</h3>
          <p className="text-xs text-(--text-secondary) mt-0.5">{t('studying.quizletOnAnki.description')}</p>
        </div>
        <Toggle on={quizletOnAnki} onChange={on => { setQuizletOnAnki(on); ankiStudy.setEnabled(on).catch(() => setQuizletOnAnki(!on)); }} />
      </div>
    </section>
  );
}
