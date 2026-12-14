import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Loader2 } from 'lucide-react';
import { maker, type MakerNote } from '../../api';
import { plainTyping } from './rows';

const plain = (html: string) => html.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();

/** Anki-style editor: any note type, every field, tags. Saves straight to Anki. */
export function AdvancedEditor({ deck, notes, onSaved }: { deck: string; notes: MakerNote[]; onSaved: () => void }) {
  const { t } = useTranslation();
  const [models, setModels] = useState<Record<string, string[]>>({});
  const [editing, setEditing] = useState<MakerNote | null>(null);
  const [model, setModel] = useState('Basic');
  const [fields, setFields] = useState<Record<string, string>>({});
  const [tags, setTags] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const form = useRef<HTMLDivElement>(null);

  useEffect(() => { maker.models().then(setModels).catch(e => setError(String(e.message ?? e))); }, []);

  const startNew = (m = model) => { setEditing(null); setModel(m); setFields({}); setTags(''); };
  const startEdit = (n: MakerNote) => { setEditing(n); setModel(n.model); setFields(n.fields); setTags(n.tags.join(' ')); };
  const fieldNames = editing ? Object.keys(editing.fields) : (models[model] ?? []);

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      const tagList = tags.split(/\s+/).filter(Boolean);
      if (editing) await maker.updateNote(editing.note_id, fields, tagList);
      else await maker.addNote(deck, model, fields, tagList);
      startNew();
      onSaved();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid gap-4 lg:grid-cols-[1fr_18rem]">
      <div ref={form} className="card space-y-3 scroll-mt-20">
        <div className="flex items-center gap-3">
          <label className="text-sm text-(--text-secondary)">{t('maker.noteType')}</label>
          <select className="input flex-1" value={model} disabled={!!editing} onChange={e => startNew(e.target.value)}>
            {Object.keys(models).map(m => <option key={m} value={m}>{m}</option>)}
          </select>
        </div>
        {fieldNames.map(f => (
          <label key={f} className="block space-y-1">
            <span className="text-xs text-(--text-secondary)">{f}</span>
            <textarea className="input w-full min-h-16" {...plainTyping} value={fields[f] ?? ''}
              onChange={e => setFields({ ...fields, [f]: e.target.value })} />
          </label>
        ))}
        {model.toLowerCase().includes('cloze') && <p className="text-xs text-(--text-secondary)">{t('maker.clozeHint', { example: '{{c1::answer}}' })}</p>}
        <label className="block space-y-1">
          <span className="text-xs text-(--text-secondary)">{t('maker.tags')}</span>
          <input className="input w-full" {...plainTyping} value={tags} onChange={e => setTags(e.target.value)} />
        </label>
        {error && <p className="text-sm text-red-400">{error}</p>}
        <div className="flex justify-end gap-2">
          {editing && <button className="btn btn-secondary inline-flex items-center justify-center gap-2 whitespace-nowrap" onClick={() => startNew()}>{t('common.cancel')}</button>}
          <button className="btn btn-primary inline-flex items-center justify-center gap-2 whitespace-nowrap" onClick={save} disabled={busy || !Object.values(fields).some(v => v.trim())}>
            {busy && <Loader2 className="w-4 h-4 animate-spin" />}
            {editing ? t('maker.saveNote') : t('maker.addNote')}
          </button>
        </div>
      </div>

      <div className="card !p-2 space-y-1 max-h-[70vh] overflow-y-auto">
        <p className="px-2 py-1 text-xs text-(--text-secondary)">{t('maker.notesInDeck', { count: notes.length })}</p>
        {notes.map(n => (
          <button key={n.note_id} onClick={() => { startEdit(n); form.current?.scrollIntoView({ behavior: 'smooth', block: 'start' }); }}
            className={`w-full text-left px-2 py-1.5 rounded-md text-sm truncate transition-colors ${
              editing?.note_id === n.note_id ? 'bg-(--accent)/10 text-(--accent)' : 'hover:bg-(--bg-tertiary)'}`}>
            {plain(Object.values(n.fields)[0] ?? '') || '…'}
          </button>
        ))}
      </div>
    </div>
  );
}
