import { useEffect, useState } from 'react';
import { useTranslation, Trans } from 'react-i18next';
import { Check, Copy, HardDrive, Play, Plus, Square, Trash2, UserPlus } from 'lucide-react';
import { syncServer, type SyncServerStatus } from '../../api';

function size(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** Settings → Sync (admins): run Anki's own sync server on this AnkiBase, so Anki on every
 *  device can sync here instead of AnkiWeb. `onUse` fills in the login form with it. */
export function SyncServerCard({ onUse }: { onUse?: (url: string, name: string) => void }) {
  const { t } = useTranslation();
  const [status, setStatus] = useState<SyncServerStatus | null>(null);
  const [busy, setBusy] = useState('');
  const [error, setError] = useState('');
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState('');
  const [password, setPassword] = useState('');
  const [copied, setCopied] = useState(false);
  const [removing, setRemoving] = useState<string | null>(null);

  useEffect(() => { syncServer.status().then(setStatus).catch(e => setError(e.message)); }, []);

  const run = async (label: string, action: () => Promise<SyncServerStatus>): Promise<SyncServerStatus | null> => {
    setBusy(label); setError('');
    try { const next = await action(); setStatus(prev => ({ ...next, url: next.url ?? prev?.url })); return next; }
    catch (e) { setError(e instanceof Error ? e.message : t('syncServer.failed')); return null; }
    finally { setBusy(''); }
  };

  const addAccount = async (e: React.FormEvent) => {
    e.preventDefault();
    const account = name.trim();
    const added = await run('add', () => syncServer.addAccount(account, password));
    if (!added) return;
    // The first account is all it takes: start the server right away.
    if (!added.running && !(await run('start', syncServer.start))?.running) return;
    if (status) onUse?.(status.url, account);
    setName(''); setPassword(''); setAdding(false);
  };

  const copy = async () => {
    if (!status) return;
    try { await navigator.clipboard.writeText(status.url); setCopied(true); setTimeout(() => setCopied(false), 1500); } catch { /* no clipboard */ }
  };

  if (!status) return error ? <section className="card text-sm text-(--error)">{error}</section> : null;
  const list = status.accounts ?? [];

  return (
    <section className="card space-y-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="font-semibold flex items-center gap-2"><HardDrive className="w-4 h-4 text-(--accent)" /> {t('syncServer.title')}</h3>
          <p className="text-xs text-(--text-secondary) mt-0.5 leading-relaxed">
            {t('syncServer.hint')}
          </p>
        </div>
        <span className={`shrink-0 text-[11px] px-2 py-0.5 rounded-full ${status.running ? 'bg-green-500/15 text-green-400' : 'bg-white/5 text-(--text-secondary)'}`}>
          {status.running ? t('syncServer.running') : status.enabled ? t('syncServer.stopped') : t('syncServer.off')}
        </span>
      </div>

      {(status.running || list.length > 0) && (
        <div className="rounded-xl bg-(--bg-tertiary)/60 p-3 space-y-1">
          <p className="text-[11px] uppercase tracking-wider text-(--text-secondary)">{t('syncServer.address')}</p>
          <div className="flex items-center gap-2">
            <code className="flex-1 min-w-0 truncate text-sm">{status.url}</code>
            <button onClick={copy} className="icon-btn" title={t('syncServer.copy')}>{copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}</button>
          </div>
          <p className="text-xs text-(--text-secondary)">{t('syncServer.addressHint')}</p>
        </div>
      )}

      <div className="space-y-2">
        <p className="text-sm font-medium">{t('syncServer.accounts')}</p>
        {list.length === 0 && <p className="text-sm text-(--text-secondary)">{t('syncServer.noAccounts')}</p>}
        {list.map(a => (
          <div key={a.name} className="flex items-center gap-3 rounded-lg px-3 py-2 bg-(--bg-tertiary)/40">
            <span className="flex-1 min-w-0 truncate text-sm">{a.name}</span>
            <span className="text-xs text-(--text-secondary)">{a.size ? size(a.size) : t('syncServer.empty')}</span>
            {onUse && status.running && (
              <button onClick={() => onUse(status.url, a.name)} className="text-xs text-(--accent)">{t('syncServer.useHere')}</button>
            )}
            <button onClick={() => setRemoving(a.name)} className="icon-btn icon-btn-danger" title={t('syncServer.remove')}><Trash2 className="w-3.5 h-3.5" /></button>
          </div>
        ))}
        {removing && (
          <div className="rounded-xl border border-red-500/40 bg-red-500/10 p-3 space-y-2 anim-rise">
            <p className="text-sm"><Trans i18nKey="syncServer.removeQ" values={{ name: removing }} components={{ b: <b /> }} /></p>
            <div className="flex flex-wrap gap-2">
              <button onClick={() => { const n = removing; setRemoving(null); run('remove', () => syncServer.removeAccount(n, false)); }} className="btn btn-secondary">{t('syncServer.keepCollection')}</button>
              <button onClick={() => { const n = removing; setRemoving(null); run('remove', () => syncServer.removeAccount(n, true)); }} className="btn btn-error">{t('syncServer.deleteToo')}</button>
              <button onClick={() => setRemoving(null)} className="btn btn-secondary">{t('common.cancel')}</button>
            </div>
          </div>
        )}
        {adding ? (
          <form onSubmit={addAccount} className="space-y-2 max-w-md anim-rise">
            <input value={name} onChange={e => setName(e.target.value)} className="input w-full" placeholder={t('syncServer.usernamePlaceholder')} required
              autoCapitalize="off" autoCorrect="off" spellCheck={false} aria-label={t('syncServer.accountName')} />
            <input type="password" value={password} onChange={e => setPassword(e.target.value)} className="input w-full" placeholder={t('syncServer.passwordPlaceholder')}
              required minLength={6} autoComplete="new-password" aria-label={t('syncServer.accountPassword')} />
            <div className="flex gap-2">
              <button type="submit" disabled={!!busy} className="btn btn-primary">{busy ? t('syncServer.settingUp') : list.length ? t('syncServer.addAccount') : t('syncServer.addAndStart')}</button>
              <button type="button" onClick={() => setAdding(false)} className="btn btn-secondary">{t('common.cancel')}</button>
            </div>
          </form>
        ) : (
          <button onClick={() => setAdding(true)} className="btn btn-secondary flex items-center gap-2">
            {list.length ? <Plus className="w-4 h-4" /> : <UserPlus className="w-4 h-4" />} {list.length ? t('syncServer.addAccount') : t('syncServer.setUp')}
          </button>
        )}
      </div>

      {list.length > 0 && (
        <div className="flex gap-2">
          {status.running ? (
            <button onClick={() => run('stop', syncServer.stop)} disabled={!!busy} className="btn btn-secondary flex items-center gap-2">
              <Square className="w-4 h-4" /> {busy === 'stop' ? t('syncServer.stopping') : t('syncServer.stop')}
            </button>
          ) : (
            <button onClick={() => run('start', syncServer.start)} disabled={!!busy} className="btn btn-primary flex items-center gap-2">
              <Play className="w-4 h-4" /> {busy === 'start' ? t('syncServer.starting') : t('syncServer.start')}
            </button>
          )}
        </div>
      )}
      {error && <p className="text-sm text-(--error) anim-rise">{error}</p>}
    </section>
  );
}
