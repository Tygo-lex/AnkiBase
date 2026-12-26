import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Check, Columns2, Loader2, X } from 'lucide-react';
import { ankiStudy, type AnkiFields } from '../../api';

/** Which note fields the Quizlet modes show as term and definition, for one Anki deck.
 *  Notes like Hanzi / Pinyin / Meaning: term Hanzi, definition Pinyin + Meaning, and so on. */
export function FieldPicker({ ankiDeckId, onClose, onSaved }: { ankiDeckId: number; onClose: () => void; onSaved: () => void }) {
  const { t } = useTranslation();
  const [data, setData] = useState<AnkiFields | null>(null);
  const [front, setFront] = useState<string[]>([]);
  const [back, setBack] = useState<string[]>([]);
  const [learnedOnly, setLearnedOnly] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    ankiStudy.fields(ankiDeckId).then(d => { setData(d); setFront(d.front); setBack(d.back); setLearnedOnly(d.learned_only ?? true); })
      .catch(e => setError(e instanceof Error ? e.message : String(e)));
  }, [ankiDeckId]);

  // Kept in the deck's field order, whatever order they were tapped in.
  const toggle = (list: string[], set: (l: string[]) => void, field: string) =>
    set(data!.fields.filter(f => (f === field ? !list.includes(f) : list.includes(f))));

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      await ankiStudy.setFields(ankiDeckId, { front, back, learned_only: learnedOnly });
      onSaved();
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };

  const side = (label: string, list: string[], set: (l: string[]) => void) => (
    <div className="space-y-2">
      <p className="text-xs font-semibold uppercase tracking-wide text-(--text-secondary)">{label}</p>
      <div className="flex flex-wrap gap-2">
        {data!.fields.map(f => {
          const on = list.includes(f);
          return (
            <button key={f} onClick={() => toggle(list, set, f)} aria-pressed={on}
              className={`chip ${on ? '!bg-(--accent) !text-white' : '!bg-(--bg-tertiary)'}`}>
              {on && <Check className="w-4 h-4" />}{f}
            </button>
          );
        })}
      </div>
    </div>
  );

  return (
    <div className="fixed inset-0 z-[60] bg-black/50 flex items-end sm:items-center justify-center sm:p-4" onClick={onClose}>
      <div className="bg-(--bg-secondary) w-full sm:max-w-lg max-h-[85dvh] overflow-y-auto rounded-t-2xl sm:rounded-2xl p-5 space-y-5 anim-rise sheet-safe-bottom"
        onClick={e => e.stopPropagation()}>
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 className="text-lg font-bold flex items-center gap-2"><Columns2 className="w-5 h-5 text-(--accent)" />{t('fieldPicker.title')}</h2>
            <p className="text-xs text-(--text-secondary) mt-1">{t('fieldPicker.description')}</p>
          </div>
          <button onClick={onClose} className="icon-btn" aria-label={t('common.close')}><X className="w-4 h-4" /></button>
        </div>
        {!data && !error && <div className="flex justify-center py-6"><Loader2 className="w-5 h-5 animate-spin" /></div>}
        {data && (
          <>
            {side(t('fieldPicker.term'), front, setFront)}
            {side(t('fieldPicker.definition'), back, setBack)}
            {data.learned != null && data.total != null && (
              <label className="flex items-start gap-3 rounded-xl bg-(--bg-tertiary) p-3 cursor-pointer">
                <input type="checkbox" className="mt-1" checked={learnedOnly} onChange={e => setLearnedOnly(e.target.checked)} />
                <span className="space-y-0.5">
                  <span className="block text-sm font-medium">{t('fieldPicker.learnedOnly')}</span>
                  <span className="block text-xs text-(--text-secondary)">
                    {t('fieldPicker.learnedCount', { learned: data.learned, total: data.total })}
                    {learnedOnly && data.learned < 4 && <> {t('fieldPicker.tooFewLearned')}</>}
                  </span>
                </span>
              </label>
            )}
          </>
        )}
        {error && <p className="text-sm text-(--error)">{error}</p>}
        <div className="flex justify-end gap-2">
          <button className="btn btn-secondary" onClick={onClose}>{t('common.cancel')}</button>
          <button className="btn btn-primary inline-flex items-center gap-2" disabled={!data || busy || !front.length || !back.length} onClick={save}>
            {busy && <Loader2 className="w-4 h-4 animate-spin" />}{t('fieldPicker.save')}
          </button>
        </div>
      </div>
    </div>
  );
}
