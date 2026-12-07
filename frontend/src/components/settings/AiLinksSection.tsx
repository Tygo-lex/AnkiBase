import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CheckCircle, ExternalLink, Loader2 } from 'lucide-react';
import { ai, type AiProvider } from '../../api';

/** Settings → AI: link your own Claude or ChatGPT subscription for the AI chat. Each user links their own. */
export function AiLinksSection() {
  const { t } = useTranslation();
  const [links, setLinks] = useState<Record<AiProvider, boolean>>({ claude: false, codex: false });
  const [token, setToken] = useState('');
  const [device, setDevice] = useState<{ url: string; code: string } | null>(null);
  const [busy, setBusy] = useState<AiProvider | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = () => ai.links().then(setLinks).catch(() => {});
  useEffect(() => { refresh(); }, []);

  // While the ChatGPT device code is shown, check every few seconds whether it was confirmed.
  useEffect(() => {
    if (!device) return;
    const timer = setInterval(() => {
      ai.codexStatus().then(s => { if (s.linked) { setDevice(null); refresh(); } }).catch(() => {});
    }, 3000);
    return () => clearInterval(timer);
  }, [device]);

  const run = async (provider: AiProvider, fn: () => Promise<unknown>) => {
    setBusy(provider);
    setError(null);
    try { await fn(); } catch (e) { setError(e instanceof Error ? e.message : String(e)); } finally { setBusy(null); }
  };

  const row = (provider: AiProvider, name: string, body: React.ReactNode) => (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-3">
        <h3 className="font-semibold flex items-center gap-2">
          {name} {links[provider] && <CheckCircle className="w-4 h-4 text-green-400" />}
        </h3>
        {links[provider] && (
          <button className="btn btn-secondary" disabled={busy === provider}
            onClick={() => run(provider, async () => { await ai.unlink(provider); await refresh(); })}>{t('aiLinks.unlink')}</button>
        )}
      </div>
      {!links[provider] && body}
    </div>
  );

  return (
    <section className="card space-y-5">
      <div>
        <h2 className="text-lg font-semibold">{t('aiLinks.title')}</h2>
        <p className="text-xs text-(--text-secondary) mt-0.5">{t('aiLinks.description')}</p>
      </div>

      {row('claude', 'Claude (Pro/Max)', (
        <div className="space-y-2">
          <p className="text-xs text-(--text-secondary)">{t('aiLinks.claudeHint')}</p>
          <code className="block text-xs bg-(--bg-secondary) rounded-md px-3 py-2">claude setup-token</code>
          <div className="flex gap-2">
            <input className="input flex-1 min-w-0" type="password" placeholder={t('aiLinks.claudePlaceholder')} value={token}
              onChange={e => setToken(e.target.value)} />
            <button className="btn btn-primary inline-flex items-center gap-2 whitespace-nowrap" disabled={!token.trim() || busy === 'claude'}
              onClick={() => run('claude', async () => { await ai.linkClaude(token.trim()); setToken(''); await refresh(); })}>
              {busy === 'claude' && <Loader2 className="w-4 h-4 animate-spin" />} {t('aiLinks.link')}
            </button>
          </div>
        </div>
      ))}

      {row('codex', 'ChatGPT (Plus/Pro)', device ? (
        <div className="space-y-2 text-sm">
          <p>{t('aiLinks.codexStep')}</p>
          <a href={device.url} target="_blank" rel="noreferrer" className="hover-accent inline-flex items-center gap-1">
            {device.url} <ExternalLink className="w-3 h-3" />
          </a>
          <p className="text-2xl font-mono tracking-widest">{device.code}</p>
          <p className="text-xs text-(--text-secondary) flex items-center gap-2"><Loader2 className="w-3 h-3 animate-spin" /> {t('aiLinks.waiting')}</p>
        </div>
      ) : (
        <button className="btn btn-primary inline-flex items-center gap-2 whitespace-nowrap" disabled={busy === 'codex'}
          onClick={() => run('codex', async () => setDevice(await ai.startCodex()))}>
          {busy === 'codex' && <Loader2 className="w-4 h-4 animate-spin" />} {t('aiLinks.linkCodex')}
        </button>
      ))}

      {error && <p className="text-sm text-red-400">{error}</p>}
    </section>
  );
}
