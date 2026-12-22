import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import i18n from 'i18next';
import { ArrowLeft, Undo2, Volume2, VolumeX, PartyPopper, Loader2, AlertTriangle } from 'lucide-react';
import { ankiStudy, decks, review, type AvTag, type ReviewCard, type ReviewState } from '../api';
import { useSessionSaver } from '../hooks/useSessionSaver';
import { StudyHub } from './StudyHub';
import { CardFrame } from './study/CardFrame';
import { mediaUrl } from './study/media';
import { useKeepAudioAwake } from '../audioKeeper';
import { ModeChips, ModeGrid, type StudyMode } from './quizlet/ModeGrid';
import { speak } from './study/speech';
import { isMuted, setMuted, useMuted } from './study/mute';
import { useMediaQuery } from '../hooks/useMediaQuery';

/** Again / Hard / Good / Easy — same colors as the stats page. */
const BUTTONS: Record<number, { label: string; color: string }> = {
  1: { label: 'stats.button.again', color: '#e66767' },
  2: { label: 'stats.button.hard', color: '#9085e9' },
  3: { label: 'stats.button.good', color: '#008300' },
  4: { label: 'stats.button.easy', color: '#3987e5' },
};

const soundsIn = (s: string) => [...s.matchAll(/\[sound:([^\]]+)\]/g)].map(m => m[1]);

/** Audio files in field order — Anki's [anki:play:q:N] numbers them in that order. */
function cardSounds(card: ReviewCard): string[] {
  const fromHtml = soundsIn(card.question + card.answer);
  const fromFields = card.fields.flatMap(f => soundsIn(f.value));
  return [...new Set([...fromFields, ...fromHtml])];
}

/** `done`: from a script in the card, which waits for it. */
type QueueItem = AvTag & { done?: () => void };

export function Study() {
  const { id } = useParams<{ id?: string }>();
  if (!id) return <StudyHub />;
  return <Reviewer key={id} deckId={Number(id)} />;
}

function Reviewer({ deckId }: { deckId: number }) {
  const { t } = useTranslation();
  const [deck, setDeck] = useState<string | null>(null);
  const [state, setState] = useState<ReviewState | null>(null);
  const [revealed, setRevealed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [reviewed, setReviewed] = useState(0);
  const [flash, setFlash] = useState<number | null>(null);
  // Quizlet's modes above the deck (Settings → Studying).
  const [modesOn, setModesOn] = useState(false);
  useEffect(() => { ankiStudy.enabled().then(r => setModesOn(r.enabled)).catch(() => {}); }, []);
  // Bluetooth headphones stay awake while the deck is open (Settings → Studying).
  useKeepAudioAwake(true);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const stopSpeechRef = useRef<(() => void) | null>(null);
  const queueRef = useRef<QueueItem[]>([]);
  const playingRef = useRef<QueueItem | null>(null);
  /** Goes up whenever the audio stops, so what was playing can't move a newer queue on. */
  const runRef = useRef(0);

  // Deck name from its id (names only — cheap).
  useEffect(() => {
    decks.names().then(d => {
      const name = Object.entries(d.decks).find(([, v]) => v === deckId)?.[0];
      if (name) setDeck(name); else setError(t('study.noDeck'));
    }).catch(e => setError(e instanceof Error ? e.message : t('study.noAnki')));
  }, [deckId, t]);

  const load = useCallback((name: string) => {
    review.current(name).then(s => { setState(s); setRevealed(false); setError(null); })
      .catch(e => setError(e instanceof Error ? e.message : i18n.t('study.loadFailed')));
    // Not on `t`: a language that loads later would load the card, and play it, again.
  }, []);
  useEffect(() => { if (deck) load(deck); }, [deck, load]);

  const card = state?.card ?? null;
  const sounds = useMemo(() => (card ? cardSounds(card) : []), [card]);
  const qSoundCount = useMemo(() => {
    if (!card) return 0;
    const idx = [...card.question.matchAll(/\[anki:play:q:(\d+)\]/g)].map(m => Number(m[1]));
    return idx.length ? Math.max(...idx) + 1 : soundsIn(card.question).length;
  }, [card]);

  // What each side plays, in the order of its play markers: from the server when it sends it
  // (sound files and {{tts}}), otherwise the [sound:] files found on the card.
  const qAv = useMemo<AvTag[]>(() => card?.av?.q ?? sounds.slice(0, qSoundCount).map(file => ({ type: 'sound', file })), [card, sounds, qSoundCount]);
  const aAv = useMemo<AvTag[]>(() => card?.av?.a ?? sounds.slice(qSoundCount).map(file => ({ type: 'sound', file })), [card, sounds, qSoundCount]);
  const hasAv = qAv.length + aAv.length > 0;

  // --- audio --------------------------------------------------------------------------
  const stopAudio = useCallback(() => {
    runRef.current++;
    const dropped = [playingRef.current, ...queueRef.current];
    queueRef.current = [];
    playingRef.current = null;
    audioRef.current?.pause();
    stopSpeechRef.current?.(); stopSpeechRef.current = null;
    // A script in the card isn't left waiting for speech that won't come.
    dropped.forEach(i => i?.done?.());
  }, []);
  const token = state?.media_token ?? '';
  const playNext = useCallback(() => {
    const item = playingRef.current = queueRef.current.shift() ?? null;
    if (!item) return;
    const run = runRef.current;
    let over = false;
    const next = () => {
      if (over || run !== runRef.current) return;
      over = true;
      playingRef.current = null;
      item.done?.();
      if (!playingRef.current) playNext();
    };
    if (item.type === 'tts') { stopSpeechRef.current = speak(item, next); return; }
    // One player for every sound: iOS lets a player that has played go on by itself.
    const a = audioRef.current ??= new Audio();
    a.onended = next; a.onerror = next;
    a.src = mediaUrl(item.file, token);
    a.play().catch(next);
  }, [token]);
  const playQueue = useCallback((items: QueueItem[]) => {
    stopAudio();
    queueRef.current = [...items];
    playNext();
  }, [stopAudio, playNext]);
  /** A script in the card speaks: after what is already playing. */
  const say = useCallback((item: QueueItem) => {
    queueRef.current.push(item);
    if (!playingRef.current) playNext();
  }, [playNext]);
  /** The script stops its speech; the card's own audio goes on. */
  const hush = useCallback(() => {
    const rest = queueRef.current.filter(i => !i.done);
    if (playingRef.current?.done) playQueue(rest); else queueRef.current = rest;
  }, [playQueue]);

  // Autoplay: question audio when a card appears, the answer's own audio on reveal (like Anki).
  // Muted: only what is tapped plays.
  const muted = useMuted();
  useEffect(() => { if (card && !isMuted()) playQueue(qAv); return stopAudio; }, [card, qAv, playQueue, stopAudio]);
  const toggleMuted = () => { if (!muted) stopAudio(); setMuted(!muted); };

  // --- actions ------------------------------------------------------------------------
  const reveal = useCallback(() => {
    if (!card || revealed) return;
    setRevealed(true);
    if (!isMuted()) playQueue(aAv);
  }, [card, revealed, playQueue, aAv]);

  const answer = useCallback(async (ease: number) => {
    if (!card || !deck || !revealed || busy) return;
    setBusy(true);
    setFlash(ease);
    stopAudio();
    try {
      const next = await review.answer(deck, card.card_id, ease);
      setReviewed(n => n + 1);
      setState(next);
      setRevealed(false);
    } catch (e) {
      setError(e instanceof Error ? e.message : t('study.saveFailed'));
    } finally {
      setBusy(false);
      setTimeout(() => setFlash(null), 250);
    }
  }, [card, deck, revealed, busy, t, stopAudio]);

  const undo = useCallback(async () => {
    if (!deck || busy || reviewed === 0) return;
    setBusy(true);
    try {
      const s = await review.undo(deck);
      setState(s); setRevealed(false); setReviewed(n => Math.max(0, n - 1));
    } catch { /* nothing to undo */ } finally { setBusy(false); }
  }, [deck, busy, reviewed]);

  const onKey = useCallback((k: { key: string; ctrl: boolean }) => {
    if (k.ctrl && (k.key === 'z' || k.key === 'Z')) { undo(); return; }
    if (k.key === ' ' || k.key === 'Enter') { if (!revealed) reveal(); else answer(3); return; }
    if (revealed && ['1', '2', '3', '4'].includes(k.key)) { answer(Number(k.key)); return; }
    if (k.key === 'r' || k.key === 'R') playQueue(revealed ? [...qAv, ...aAv] : qAv);
  }, [revealed, reveal, answer, undo, playQueue, qAv, aAv]);

  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (['INPUT', 'TEXTAREA', 'SELECT'].includes(t.tagName) || t.isContentEditable) return;
      if ([' ', 'Enter', '1', '2', '3', '4'].includes(e.key)) e.preventDefault();
      onKey({ key: e.key, ctrl: e.ctrlKey || e.metaKey });
    };
    window.addEventListener('keydown', h);
    return () => window.removeEventListener('keydown', h);
  }, [onKey]);

  // Progress for the Study hub.
  const session = useSessionSaver('anki', deckId);
  useEffect(() => {
    if (!deck || !state) return;
    if (!state.card) { session.remove(); return; }
    if (reviewed === 0) return;
    const left = state.counts.new + state.counts.learn + state.counts.review;
    session.save({ title: deck, detail: t('study.left', { n: left }), progress_done: reviewed, progress_total: reviewed + left });
  }, [deck, state, reviewed, session, t]);

  // --- render ---------------------------------------------------------------------------
  const crumbs = deck?.split('::') ?? [];
  const header = (
    <div className="study-top flex items-center gap-3">
      <Link to="/" className="icon-btn shrink-0" title={t('study.backToDecks')}><ArrowLeft className="w-4 h-4" /></Link>
      <div className="min-w-0 flex-1">
        {crumbs.length > 1 && <p className="text-[11px] text-(--text-secondary) truncate">{crumbs.slice(0, -1).join(' › ')}</p>}
        <p className="font-semibold truncate">{crumbs[crumbs.length - 1] ?? '…'}</p>
      </div>
      {state && (
        <div className="flex items-center gap-2.5 text-sm font-semibold tabular-nums" title={t('study.countsTitle')}>
          <span style={{ color: '#3987e5' }}>{state.counts.new}</span>
          <span style={{ color: '#e66767' }}>{state.counts.learn}</span>
          <span style={{ color: '#199e70' }}>{state.counts.review}</span>
        </div>
      )}
      <button onClick={toggleMuted} aria-pressed={muted} title={t(muted ? 'study.unmute' : 'study.mute')}
        className={`icon-btn shrink-0 ${muted ? 'text-(--accent)' : ''}`}>
        {muted ? <VolumeX className="w-4 h-4" /> : <Volume2 className="w-4 h-4" />}
      </button>
      <button onClick={undo} disabled={!reviewed || busy} title={t('study.undoTitle')} className="icon-btn shrink-0 disabled:opacity-30"><Undo2 className="w-4 h-4" /></button>
    </div>
  );
  // The mode tiles step aside once you start reviewing.
  const showModes = modesOn && !reviewed && !revealed;
  const modeBar = showModes && <AnkiModeBar deckId={deckId} />;

  if (error) {
    return (
      <div className="max-w-2xl mx-auto space-y-4">
        {header}
{modeBar}
        <div className="card text-center space-y-3 py-10 anim-pop">
          <AlertTriangle className="w-8 h-8 mx-auto text-(--warning)" />
          <p>{error}</p>
          {deck && <button onClick={() => load(deck)} className="btn btn-primary">{t('study.tryAgain')}</button>}
        </div>
      </div>
    );
  }

  if (!state) {
    return (
      <div className="max-w-2xl mx-auto space-y-4">
        {header}
{modeBar}
        <div className="card flex items-center justify-center py-24"><Loader2 className="w-6 h-6 animate-spin text-(--text-secondary)" /></div>
      </div>
    );
  }

  if (!card) {
    return (
      <div className="max-w-2xl mx-auto space-y-4">
        {header}
{modeBar}
        <div className="card text-center space-y-4 py-14 anim-pop">
          <PartyPopper className="w-10 h-10 mx-auto text-(--accent)" />
          <div>
            <h2 className="text-xl font-bold">{t('study.congrats')}</h2>
            <p className="text-sm text-(--text-secondary) mt-1">
              {reviewed ? t('study.reviewedThisSession', { count: reviewed }) : ''}{t('study.comeBack')}
            </p>
          </div>
          <div className="flex justify-center gap-2">
            <Link to="/" className="btn btn-primary">{t('study.backToDecks')}</Link>
            <Link to="/study" className="btn btn-secondary">{t('study.studyHub')}</Link>
          </div>
        </div>
      </div>
    );
  }

  const labels = card.next_reviews;
  return (
    <div className="max-w-2xl mx-auto space-y-4 pb-28 sm:pb-6">
      {header}
{modeBar}

      <div key={card.card_id} className={`card !p-0 overflow-hidden relative anim-card transition-shadow duration-200 study-card flex flex-col justify-center ${showModes ? 'with-modes' : ''}`}
        style={flash ? { boxShadow: `0 0 0 2px ${BUTTONS[flash].color}` } : undefined}>
        <CardFrame html={revealed ? card.answer : card.question} css={card.css} token={state.media_token}
          side={revealed ? 'a' : 'q'} events={{
            onTap: () => { if (!revealed) reveal(); },
            onKey,
            onPlay: (i, side) => {
              const item = card.av ? (side === 'q' ? qAv : aAv)[i] : (sounds[i] ? { type: 'sound' as const, file: sounds[i] } : undefined);
              playQueue(item ? [item] : side === 'q' ? qAv : aAv);
            },
            onPlayFile: file => playQueue([{ type: 'sound', file }]),
            onSay: (tag, done) => say({ type: 'tts', ...tag, done }),
            onHush: hush,
          }} />
        {hasAv && (
          <button onClick={() => playQueue(revealed ? [...qAv, ...aAv] : qAv)} title={t('study.replay')}
            className="absolute top-3 right-3 icon-btn"><Volume2 className="w-4 h-4" /></button>
        )}
        {busy && <div className="absolute inset-0 bg-(--bg-secondary)/40 flex items-center justify-center"><Loader2 className="w-6 h-6 animate-spin" /></div>}
      </div>

      {/* Answer bar — pinned to the bottom on phones (the tab bar hides while studying) */}
      <div className="answer-bar fixed sm:static bottom-0 left-0 right-0 px-4 sm:px-0 pt-3 sm:pt-0 z-30 bg-(--bg-primary)/95 sm:bg-transparent backdrop-blur sm:backdrop-blur-none">
        {!revealed ? (
          <button onClick={reveal} className="btn btn-primary w-full h-14 text-base font-semibold">
            {t('study.showAnswer')} <span className="opacity-60 text-xs ml-1.5 hidden sm:inline">{t('study.space')}</span>
          </button>
        ) : (
          <div className="grid gap-2 anim-rise" style={{ gridTemplateColumns: `repeat(${card.buttons.length}, minmax(0,1fr))` }}>
            {card.buttons.map((ease, i) => {
              const b = BUTTONS[ease] ?? BUTTONS[3];
              return (
                <button key={ease} onClick={() => answer(ease)} disabled={busy}
                  className="answer-btn h-14 rounded-xl flex flex-col items-center justify-center gap-0.5 font-semibold text-sm active:scale-[0.97] transition disabled:opacity-60"
                  style={{ '--btn': b.color } as React.CSSProperties}>
                  <span className="answer-btn-label">{t(b.label)}</span>
                  <span className="text-[11px] font-normal text-(--text-secondary) tabular-nums">{labels[i] ?? ''}<span className="hidden sm:inline opacity-60">{labels[i] ? ' · ' : ''}{ease}</span></span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      {state.mode === 'legacy' && (
        <p className="text-[11px] text-(--text-secondary) text-center">{t('study.legacy')}</p>
      )}
    </div>
  );
}

/** Quizlet's modes above an Anki deck (per-profile setting). Practising there never answers Anki
 *  cards. No Flashcards: on an Anki deck that's what Anki's own reviewer does, and better. */
function AnkiModeBar({ deckId }: { deckId: number }) {
  const navigate = useNavigate();
  const phone = useMediaQuery('(max-width: 639px)');
  const open = (mode: StudyMode) =>
    ankiStudy.open(deckId).then(r => navigate(`/quizlet/${r.quizlet_deck_id}/study?mode=${mode}&anki=${deckId}`));
  return phone
    ? <ModeChips onModeClick={open} exclude={['flashcards']} />
    : <ModeGrid activeMode={null} onModeClick={open} exclude={['flashcards']} />;
}
