import { useCallback, useEffect, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { ArrowLeft, Loader2 } from 'lucide-react';
import { ankiStudy, decks, maker, type MakerLanguages, type MakerNote } from '../../api';
import { SimpleEditor } from './SimpleEditor';
import { newRow, type Row } from './rows';
import { AdvancedEditor } from './AdvancedEditor';
import { SpeechLanguages } from './SpeechLanguages';

type Mode = 'simple' | 'advanced';
const MODE_KEY = 'ankibase.makerMode';

/** Notes the simple editor can show as a plain row: two fields, text only. */
const isPlainSimple = (n: MakerNote) => n.simple && !Object.values(n.fields).some(v => /<img|\[sound:/i.test(v));
/** Note types the simple editor writes now (bigger text, the deck's TTS languages). */
const isAnkiBaseType = (n: MakerNote) => n.model.startsWith('AnkiBase (');
const NO_LANGUAGES: MakerLanguages = { term: null, definition: null };
const text = (html: string) => html.replace(/<br\s*\/?>/gi, '\n').replace(/<[^>]+>/g, '').replace(/&nbsp;/g, ' ').trim();

/** Make or edit an Anki deck, Quizlet-style (simple) or Anki-style (advanced). Both write real Anki notes. */
export function DeckMaker() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { deck: deckParam } = useParams<{ deck?: string }>();
  const existing = deckParam ? decodeURIComponent(deckParam) : null;

  const [mode, setMode] = useState<Mode>(() => {
    try { return localStorage.getItem(MODE_KEY) === 'advanced' ? 'advanced' : 'simple'; } catch { return 'simple'; }
  });
  const [title, setTitle] = useState(existing ?? '');
  const [notes, setNotes] = useState<MakerNote[]>([]);
  const [rows, setRows] = useState<Row[]>(existing ? [] : [newRow(), newRow(), newRow()]);
  const [deleted, setDeleted] = useState<number[]>([]);
  const [reverse, setReverse] = useState(false);
  const [languages, setLanguages] = useState<MakerLanguages>(NO_LANGUAGES);
  const [savedLanguages, setSavedLanguages] = useState<MakerLanguages>(NO_LANGUAGES);
  const [loading, setLoading] = useState(!!existing);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async (name: string) => {
    const r = await maker.deck(name);
    setNotes(r.notes);
    const langs = r.languages ?? NO_LANGUAGES;
    setLanguages(langs);
    setSavedLanguages(langs);
    setRows(r.notes.filter(isPlainSimple).map(n => {
      const [term = '', definition = ''] = Object.values(n.fields);
      const row = { note_id: n.note_id, term: text(term), definition: text(definition) };
      return newRow({ ...row, orig: row.term + '\u0000' + row.definition, html: [term, definition] });
    }));
    setDeleted([]);
  }, []);

  useEffect(() => {
    if (!existing) return;
    load(existing).catch(e => setError(e instanceof Error ? e.message : String(e))).finally(() => setLoading(false));
  }, [existing, load]);

  const switchMode = (m: Mode) => {
    setMode(m);
    try { localStorage.setItem(MODE_KEY, m); } catch { /* private window */ }
  };

  const deckName = title.trim();
  const save = async (practise: boolean) => {
    if (!deckName) { setError(t('maker.needTitle')); return; }
    setBusy(true);
    setError(null);
    try {
      // Other languages, or notes still on Anki's Basic type: every row goes along, so the
      // server moves them all to the deck's note type (scheduling stays).
      const everyRow = languages.term !== savedLanguages.term || languages.definition !== savedLanguages.definition
        || notes.some(n => isPlainSimple(n) && !isAnkiBaseType(n));
      const filled = rows.filter(r => (r.term.trim() || r.definition.trim() || r.term_image || r.definition_image)
        && (everyRow || !r.note_id || r.term_image || r.definition_image || r.term + '\u0000' + r.definition !== r.orig));
      const untouched = (r: Row) => !!r.html && !r.term_image && !r.definition_image && r.term + '\u0000' + r.definition === r.orig;
      await maker.saveSimple(deckName, filled.map(r => untouched(r)
        ? { note_id: r.note_id, term: r.html![0], definition: r.html![1] }
        : { note_id: r.note_id, term: r.term, definition: r.definition, term_image: r.term_image, definition_image: r.definition_image }), deleted, reverse, languages);
      if (practise) {
        const id = (await decks.names()).decks[deckName];
        const { quizlet_deck_id } = await ankiStudy.open(id);
        navigate(`/quizlet/${quizlet_deck_id}/study?mode=learn&anki=${id}`);
      } else {
        navigate(`/maker/${encodeURIComponent(deckName)}`, { replace: true });
        await load(deckName);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const deleteRow = (row: Row) => {
    if (row.note_id) setDeleted(d => [...d, row.note_id!]);
    setRows(rows.filter(r => r.key !== row.key));
  };

  const actions = (
    <>
      <button className="btn btn-secondary inline-flex items-center justify-center gap-2 whitespace-nowrap" disabled={busy} onClick={() => save(false)}>{existing ? t('maker.save') : t('maker.create')}</button>
      <button className="btn btn-primary inline-flex items-center justify-center gap-2 whitespace-nowrap" disabled={busy} onClick={() => save(true)}>
        {busy && <Loader2 className="w-4 h-4 animate-spin" />} {t('maker.createAndPractise')}
      </button>
    </>
  );

  if (loading) return <div className="flex justify-center py-16"><Loader2 className="w-6 h-6 animate-spin" /></div>;

  return (
    <div className="max-w-4xl mx-auto space-y-4 pb-8">
      <button onClick={() => navigate('/')} className="flex items-center gap-2 text-(--text-secondary) hover-accent text-sm">
        <ArrowLeft className="w-4 h-4" /> {t('maker.back')}
      </button>

      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-xl sm:text-2xl font-bold flex-1">{existing ? t('maker.editTitle') : t('maker.newTitle')}</h1>
        <div className="flex rounded-lg bg-(--bg-secondary) p-1 text-sm">
          {(['simple', 'advanced'] as Mode[]).map(m => (
            <button key={m} onClick={() => switchMode(m)}
              className={`px-3 py-1.5 rounded-md transition-colors ${mode === m ? 'bg-(--accent) text-white' : 'text-(--text-secondary) hover:text-white'}`}>
              {t(`maker.${m}`)}
            </button>
          ))}
        </div>
        {mode === 'simple' && <div className="hidden sm:flex gap-3">{actions}</div>}
      </div>

      <input className="input w-full text-lg font-semibold" placeholder={t('maker.titlePlaceholder')} value={title} enterKeyHint="done"
        disabled={!!existing} onChange={e => setTitle(e.target.value)} />
      {error && <p className="text-sm text-red-400">{error}</p>}

      {mode === 'simple' ? (
        <>
          {!existing && (
            <label className="flex items-center gap-2 text-sm text-(--text-secondary)">
              <input type="checkbox" checked={reverse} onChange={e => setReverse(e.target.checked)} />
              {t('maker.reverse')}
            </label>
          )}
          <SpeechLanguages value={languages} onChange={setLanguages} />
          <SimpleEditor rows={rows} setRows={setRows} readOnly={notes.filter(n => !isPlainSimple(n))}
            onDelete={deleteRow} onOpenAdvanced={() => switchMode('advanced')} />
          {/* On a phone the buttons stay at hand above the tab bar, however long the list gets */}
          <div className="maker-actions sm:hidden sticky z-30 grid grid-cols-[2fr_3fr] gap-2 p-2 [&>button]:px-2 [&>button]:text-sm rounded-xl bg-(--bg-secondary) shadow-xl">{actions}</div>
        </>
      ) : deckName ? (
        <AdvancedEditor deck={deckName} notes={notes} onSaved={() => load(deckName).catch(() => {})} />
      ) : (
        <p className="text-sm text-(--text-secondary)">{t('maker.needTitle')}</p>
      )}
    </div>
  );
}
