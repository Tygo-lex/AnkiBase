import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrowLeftRight, ImagePlus, Plus, Trash2, X } from 'lucide-react';
import type { MakerNote } from '../../api';
import { newRow, parsePaste, plainTyping, type Row } from './rows';

function readImage(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result as string);
    r.onerror = reject;
    r.readAsDataURL(file);
  });
}

function ImageSlot({ value, onChange }: { value?: string | null; onChange: (v: string | null) => void }) {
  const { t } = useTranslation();
  if (value) {
    return (
      <div className="relative w-20 h-14 shrink-0">
        <img src={value} alt="" className="w-full h-full object-cover rounded-md" />
        <button onClick={() => onChange(null)} className="absolute -top-2 -right-2 icon-btn !p-1" title={t('maker.removeImage')}>
          <X className="w-3 h-3" />
        </button>
      </div>
    );
  }
  return (
    <label className="w-20 h-14 shrink-0 rounded-md border border-dashed border-white/25 flex flex-col items-center justify-center gap-0.5 text-[11px] text-(--text-secondary) cursor-pointer hover:border-(--accent) hover:text-white transition-colors">
      <ImagePlus className="w-4 h-4" />
      {t('maker.image')}
      <input type="file" accept="image/*" className="hidden"
        onChange={e => { const f = e.target.files?.[0]; if (f) readImage(f).then(onChange); }} />
    </label>
  );
}

/** Quizlet-style editor: numbered term/definition rows. Every row is an Anki note (Basic). */
export function SimpleEditor({ rows, setRows, readOnly, onDelete, onOpenAdvanced }: {
  rows: Row[];
  setRows: (rows: Row[]) => void;
  readOnly: MakerNote[];
  onDelete: (row: Row) => void;
  onOpenAdvanced: () => void;
}) {
  const { t } = useTranslation();
  const [pasting, setPasting] = useState(false);
  const [paste, setPaste] = useState('');

  const update = (key: string, patch: Partial<Row>) => setRows(rows.map(r => r.key === key ? { ...r, ...patch } : r));
  const importPaste = () => {
    const parsed = parsePaste(paste).map(([term, definition]) => newRow({ term, definition }));
    setRows([...rows.filter(r => r.term || r.definition || r.note_id), ...parsed]);
    setPaste('');
    setPasting(false);
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <button className="btn btn-secondary inline-flex items-center justify-center gap-2 whitespace-nowrap" onClick={() => setPasting(p => !p)}>
          <Plus className="w-4 h-4" /> {t('maker.import')}
        </button>
        <div className="flex-1" />
        <button className="icon-btn" title={t('maker.swap')}
          onClick={() => setRows(rows.map(r => ({ ...r, term: r.definition, definition: r.term, term_image: r.definition_image, definition_image: r.term_image })))}>
          <ArrowLeftRight className="w-4 h-4" />
        </button>
      </div>

      {pasting && (
        <div className="card space-y-2">
          <p className="text-xs text-(--text-secondary)">{t('maker.importHint')}</p>
          <textarea value={paste} onChange={e => setPaste(e.target.value)} rows={6} autoFocus
            className="input w-full font-mono text-sm" {...plainTyping} placeholder={'hond\tdog\nkat\tcat'} />
          <div className="flex justify-end gap-2">
            <button className="btn btn-secondary inline-flex items-center justify-center gap-2 whitespace-nowrap" onClick={() => setPasting(false)}>{t('common.cancel')}</button>
            <button className="btn btn-primary inline-flex items-center justify-center gap-2 whitespace-nowrap" onClick={importPaste} disabled={!parsePaste(paste).length}>
              {t('maker.importRows', { count: parsePaste(paste).length })}
            </button>
          </div>
        </div>
      )}

      {rows.map((r, i) => (
        <div key={r.key} className="card space-y-3">
          <div className="flex items-center justify-between">
            <span className="font-semibold text-sm">{i + 1}</span>
            <button className="icon-btn icon-btn-danger" title={t('maker.deleteRow')} onClick={() => onDelete(r)}>
              <Trash2 className="w-3.5 h-3.5" />
            </button>
          </div>
          <div className="flex flex-col sm:flex-row gap-3 sm:items-start">
            {/* On a phone: the term with its picture, then the definition with its picture */}
            <div className="flex flex-1 gap-3 items-start min-w-0">
              <ImageSlot value={r.term_image} onChange={v => update(r.key, { term_image: v })} />
              <label className="flex-1 min-w-0 space-y-1">
                <input className="input w-full" value={r.term} enterKeyHint="next" {...plainTyping}
                  onChange={e => update(r.key, { term: e.target.value })} />
                <span className="text-[11px] uppercase tracking-wide text-(--text-secondary)">{t('maker.term')}</span>
              </label>
            </div>
            <div className="flex flex-1 gap-3 items-start min-w-0">
              <label className="flex-1 min-w-0 space-y-1">
                <input className="input w-full" value={r.definition} enterKeyHint="next" {...plainTyping}
                  onChange={e => update(r.key, { definition: e.target.value })} />
                <span className="text-[11px] uppercase tracking-wide text-(--text-secondary)">{t('maker.definition')}</span>
              </label>
              <ImageSlot value={r.definition_image} onChange={v => update(r.key, { definition_image: v })} />
            </div>
          </div>
        </div>
      ))}

      <button className="card w-full py-5 text-center font-semibold hover-accent" onClick={() => setRows([...rows, newRow()])}>
        <Plus className="w-4 h-4 inline mr-1" /> {t('maker.addRow')}
      </button>

      {readOnly.length > 0 && (
        <div className="card space-y-2">
          <div className="flex items-center justify-between gap-3">
            <p className="text-sm text-(--text-secondary)">{t('maker.otherNotes', { count: readOnly.length })}</p>
            <button className="btn btn-secondary inline-flex items-center justify-center gap-2 whitespace-nowrap" onClick={onOpenAdvanced}>{t('maker.openAdvanced')}</button>
          </div>
        </div>
      )}
    </div>
  );
}
