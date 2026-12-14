import { useEffect, useRef, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { Loader2, Paperclip, Send, Wrench, X } from 'lucide-react';
import { ai, decks, ankiStudy, type AiProvider } from '../api';
import { hasServer, isNative, useAppStatus } from '../native';

/** On a phone the return key adds a line; the send button sends. */
const touch = typeof window !== 'undefined' && window.matchMedia?.('(pointer: coarse)').matches;

interface Message { role: 'user' | 'assistant'; text: string; files?: string[]; tools?: string[]; decks?: string[] }

/** Chat with your own Claude or ChatGPT subscription; it turns uploads into term/definition Anki decks. */
export function Chat() {
  const { t } = useTranslation();
  const [links, setLinks] = useState<Record<AiProvider, boolean> | null>(null);
  const [provider, setProvider] = useState<AiProvider>('claude');
  const [messages, setMessages] = useState<Message[]>([]);
  const [input, setInput] = useState('');
  const [files, setFiles] = useState<File[]>([]);
  const [conversation, setConversation] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const bottom = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const app = useAppStatus();
  const available = hasServer(app) && (!isNative || !!app?.server_login);

  useEffect(() => {
    if (!available) return;
    ai.links().then(l => {
      setLinks(l);
      if (!l.claude && l.codex) setProvider('codex');
    }).catch(e => setError(e instanceof Error ? e.message : String(e)));
  }, [available]);
  useEffect(() => { bottom.current?.scrollIntoView({ behavior: 'smooth' }); }, [messages]);

  const send = async () => {
    if (busy || (!input.trim() && !files.length)) return;
    const form = new FormData();
    form.append('provider', provider);
    form.append('message', input.trim() || t('chat.defaultPrompt'));
    if (conversation) form.append('conversation_id', conversation);
    files.forEach(f => form.append('files', f));
    setMessages(m => [...m, { role: 'user', text: input.trim(), files: files.map(f => f.name) }, { role: 'assistant', text: '', tools: [] }]);
    setInput('');
    setFiles([]);
    setBusy(true);
    setError(null);
    const patchLast = (fn: (m: Message) => Message) => setMessages(m => [...m.slice(0, -1), fn(m[m.length - 1])]);
    try {
      await ai.chat(form, e => {
        if (e.type === 'text') patchLast(m => ({ ...m, text: m.text + e.text }));
        else if (e.type === 'tool') patchLast(m => ({ ...m, tools: [...(m.tools ?? []), e.name] }));
        else if (e.type === 'deck') patchLast(m => ({ ...m, decks: [...new Set([...(m.decks ?? []), e.deck])] }));
        else if (e.type === 'done') setConversation(e.conversation_id);
        else if (e.type === 'error') setError(e.message);
      });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const practise = async (deck: string) => {
    const id = (await decks.names()).decks[deck];
    if (!id) return;
    const { quizlet_deck_id } = await ankiStudy.open(id);
    navigate(`/quizlet/${quizlet_deck_id}/study?mode=learn&anki=${id}`);
  };

  if (!available) {
    return (
      <div className="max-w-2xl mx-auto card text-center space-y-3 py-10">
        <h1 className="text-xl font-bold">{t('chat.title')}</h1>
        <p className="text-sm text-(--text-secondary)">{t('chat.needsServer')}</p>
        <Link to="/settings?tab=server" className="btn btn-primary inline-flex">{t('chat.connectServer')}</Link>
      </div>
    );
  }

  if (links && !links.claude && !links.codex) {
    return (
      <div className="max-w-2xl mx-auto card text-center space-y-3 py-10">
        <h1 className="text-xl font-bold">{t('chat.title')}</h1>
        <p className="text-sm text-(--text-secondary)">{t('chat.notLinked')}</p>
        <Link to="/settings?tab=ai" className="btn btn-primary inline-flex">{t('chat.linkAccount')}</Link>
      </div>
    );
  }

  return (
    <div className={`max-w-3xl mx-auto flex flex-col chat-page relative rounded-xl ${dragging ? 'ring-2 ring-(--accent)' : ''}`}
      onDragOver={e => { if (e.dataTransfer.types.includes('Files')) { e.preventDefault(); setDragging(true); } }}
      onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node)) setDragging(false); }}
      onDrop={e => { e.preventDefault(); setDragging(false); setFiles(f => [...f, ...Array.from(e.dataTransfer.files)]); }}
      onPaste={e => { const pasted = Array.from(e.clipboardData.files); if (pasted.length) { e.preventDefault(); setFiles(f => [...f, ...pasted]); } }}>
      {dragging && (
        <div className="absolute inset-0 z-20 rounded-xl bg-(--bg-primary)/80 flex items-center justify-center text-lg font-semibold pointer-events-none">
          {t('chat.dropHere')}
        </div>
      )}
      <div className="flex items-center gap-2 sm:gap-3 pb-3">
        <h1 className="text-xl sm:text-2xl font-bold flex-1 min-w-0 truncate">{t('chat.title')}</h1>
        <select className="input w-auto min-w-0" value={provider} onChange={e => setProvider(e.target.value as AiProvider)} disabled={busy}>
          {links?.claude && <option value="claude">Claude</option>}
          {links?.codex && <option value="codex">ChatGPT (Codex)</option>}
        </select>
        {messages.length > 0 && (
          <button className="btn btn-secondary" disabled={busy} onClick={() => { setMessages([]); setConversation(null); }}>{t('chat.new')}</button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto overscroll-contain space-y-3 pr-1">
        {messages.length === 0 && <p className="card text-sm text-(--text-secondary)">{t('chat.intro')}</p>}
        {messages.map((m, i) => (
          <div key={i} className={`card max-w-[85%] whitespace-pre-wrap text-sm ${m.role === 'user' ? 'ml-auto bg-(--accent)/10' : ''}`}>
            {m.text || (busy && i === messages.length - 1 ? <Loader2 className="w-4 h-4 animate-spin" /> : null)}
            {m.files?.length ? <p className="mt-2 text-xs text-(--text-secondary)">📎 {m.files.join(', ')}</p> : null}
            {m.tools?.length ? (
              <p className="mt-2 text-xs text-(--text-secondary) flex items-center gap-1"><Wrench className="w-3 h-3" /> {m.tools.join(', ')}</p>
            ) : null}
            {m.decks?.map(deck => (
              <button key={deck} className="btn btn-primary mt-3 inline-flex" onClick={() => practise(deck)}>{t('chat.practise', { deck })}</button>
            ))}
          </div>
        ))}
        {error && <p className="text-sm text-red-400">{error}</p>}
        <div ref={bottom} />
      </div>

      <div className="pt-3 space-y-2">
        {files.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {files.map((f, i) => (
              <span key={i} className="text-xs bg-(--bg-secondary) rounded-md px-2 py-1 inline-flex items-center gap-1 max-w-full">
                <span className="truncate">{f.name}</span>
                <button className="p-1 -m-1 shrink-0" aria-label={t('chat.removeFile')} onClick={() => setFiles(files.filter((_, j) => j !== i))}><X className="w-3 h-3" /></button>
              </span>
            ))}
          </div>
        )}
        <div className="flex gap-2 items-end">
          <label className="icon-btn cursor-pointer shrink-0 min-h-11 min-w-11 flex items-center justify-center" title={t('chat.attach')}>
            <Paperclip className="w-4 h-4" />
            <input type="file" multiple accept="image/*,.pdf,.txt,.md,.docx" className="hidden"
              onChange={e => { setFiles([...files, ...Array.from(e.target.files ?? [])]); e.target.value = ''; }} />
          </label>
          <textarea className="input flex-1 min-h-11 max-h-40" rows={1} value={input} placeholder={t('chat.placeholder')}
            onChange={e => setInput(e.target.value)}
            onKeyDown={e => { if (e.key === 'Enter' && !e.shiftKey && !touch && !e.nativeEvent.isComposing) { e.preventDefault(); send(); } }} />
          <button className="btn btn-primary shrink-0 inline-flex items-center min-h-11" aria-label={t('chat.send')} onClick={send} disabled={busy || (!input.trim() && !files.length)}>
            {busy ? <Loader2 className="w-4 h-4 animate-spin" /> : <Send className="w-4 h-4" />}
          </button>
        </div>
      </div>
    </div>
  );
}
