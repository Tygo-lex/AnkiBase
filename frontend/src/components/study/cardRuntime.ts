/** What a card's own scripts find in its frame (CardFrame.tsx), before any of them runs.
 *
 *  Card templates expect to run in a normal page inside Anki. In our sandboxed frame some of
 *  that is missing or refused, and one refusal stops the whole script:
 *  - `speechSynthesis` is silent there on iOS (it wants a tap in that very frame, and each
 *    side is a new one): spoken by the app instead, in line with the card's other audio
 *  - `localStorage` / `sessionStorage` throw: replaced by a store the app keeps in memory, so
 *    what the front remembers is still there on the back
 *  - `new Audio('file.mp3')` and `audio.src = …`: pointed at the collection's media
 *  - `pycmd('play:q:0')`, `pycmd('replay')`, `pycmd('ans')` and Anki's shown / update hooks
 *  Muted, what a card starts by itself stays silent; what is tapped still plays. */

export type StoreKind = 'localStorage' | 'sessionStorage';
const stores: Record<StoreKind, Record<string, string>> = { localStorage: {}, sessionStorage: {} };
const MAX_STORE = 200_000;

/** A card's script stored something (null: removed it; no key: cleared the store). */
export function cardStore(kind: string, key: string | null, value: string | null) {
  if (kind !== 'localStorage' && kind !== 'sessionStorage') return;
  if (key === null) { stores[kind] = {}; return; }
  const next = { ...stores[kind] };
  if (value === null) delete next[key]; else next[key] = value;
  if (JSON.stringify(next).length <= MAX_STORE) stores[kind] = next;
}

/** JSON that is safe inside a <script>. */
const json = (value: unknown) => JSON.stringify(value).replace(/</g, '\\u003c').replace(/\u2028/g, '\\u2028').replace(/\u2029/g, '\\u2029');

/* Runs in the frame, from its source text: nothing from outside the function is in reach. */
/* eslint-disable @typescript-eslint/no-explicit-any */
function runtime(cfg: { id: string; side: string; muted: boolean; media: [string, string]; stores: Record<string, Record<string, string>> }) {
  const win = window as any;
  let muted = cfg.muted;
  let tapped = 0;
  const send = (m: any) => { m.ankiFrame = cfg.id; parent.postMessage(m, '*'); };
  const tap = (e: Event) => { if (e.isTrusted) tapped = Date.now(); };
  document.addEventListener('click', tap, true);
  document.addEventListener('keydown', tap, true);
  const mayPlay = () => !muted || Date.now() - tapped < 1500;
  const define = (name: string, value: any) => {
    try { Object.defineProperty(win, name, { value, configurable: true, writable: true }); } catch { /* keep the browser's */ }
  };

  // Storage
  for (const kind of ['localStorage', 'sessionStorage']) {
    const data = new Map<string, string>(Object.entries(cfg.stores[kind]));
    const api: any = {
      getItem: (k: any) => data.get(String(k)) ?? null,
      setItem: (k: any, v: any) => { data.set(String(k), String(v)); send({ type: 'store', kind, key: String(k), value: String(v) }); },
      removeItem: (k: any) => { data.delete(String(k)); send({ type: 'store', kind, key: String(k), value: null }); },
      clear: () => { data.clear(); send({ type: 'store', kind, key: null, value: null }); },
      key: (i: number) => [...data.keys()][i] ?? null,
    };
    define(kind, new Proxy(api, {
      get: (t, k) => (k === 'length' ? data.size : k in t ? t[k] : typeof k === 'string' ? data.get(k) : undefined),
      set: (t, k, v) => { t.setItem(k, v); return true; },
      has: (t, k) => k in t || data.has(String(k)),
      deleteProperty: (t, k) => { t.removeItem(k); return true; },
    }));
  }

  // Speech
  const real = win.speechSynthesis;
  const fire = (target: any, type: string, more: any = {}) => {
    const event = { type, target, utterance: target, charIndex: 0, elapsedTime: 0, name: '', ...more };
    for (const f of [target['on' + type], ...(target.heard?.[type] ?? [])]) {
      try { if (typeof f === 'function') f.call(target, event); } catch (e) { console.error(e); }
    }
  };
  class Heard {
    heard: Record<string, any[]> = {};
    addEventListener(type: string, f: any) { (this.heard[type] ??= []).push(f); }
    removeEventListener(type: string, f: any) { this.heard[type] = (this.heard[type] ?? []).filter(x => x !== f); }
  }
  class Utterance extends Heard {
    text: string; lang = ''; voice: any = null; rate = 1; pitch = 1; volume = 1;
    constructor(text: any = '') { super(); this.text = String(text); }
  }
  let queue: Utterance[] = [];
  let current: Utterance | null = null;
  let key = 0;
  const next = () => {
    if (current || !queue.length) return;
    const u = current = queue.shift()!;
    send({ type: 'say', key: ++key, text: String(u.text), lang: String(u.lang || u.voice?.lang || ''), voice: u.voice?.name ?? '', rate: Number(u.rate) || 1 });
    setTimeout(() => fire(u, 'start'));
  };
  const said = () => { const u = current; current = null; if (u) fire(u, 'end'); next(); };
  const LANGS = ['zh-CN', 'zh-TW', 'zh-HK', 'ja-JP', 'ko-KR', 'en-US', 'en-GB', 'nl-NL', 'nl-BE', 'de-DE', 'fr-FR', 'es-ES', 'it-IT', 'pt-PT', 'pt-BR', 'ru-RU'];
  class Synth extends Heard {
    paused = false;
    private voicesHandler: any = null;
    get speaking() { return !!current; }
    get pending() { return queue.length > 0; }
    getVoices() {
      const voices = (real?.getVoices?.() ?? []).map((v: any) => ({ name: v.name, lang: v.lang.replace('_', '-'), voiceURI: v.voiceURI, localService: v.localService, default: v.default }));
      // Until the device names its voices: one per language, so a script that looks for one goes on.
      return voices.length ? voices : LANGS.map((lang, i) => ({ name: lang, lang, voiceURI: lang, localService: true, default: i === 0 }));
    }
    speak(u: any) {
      if (!mayPlay() || !String(u?.text ?? '').trim()) { setTimeout(() => u && fire(u, 'end')); return; }
      queue.push(u);
      next();
    }
    cancel() {
      queue = [];
      const u = current;
      current = null;
      if (u) { send({ type: 'hush' }); setTimeout(() => fire(u, 'end')); }
    }
    pause() {}
    resume() {}
    // The voices are there from the start; scripts that wait for them are told so.
    addEventListener(type: string, f: any) { super.addEventListener(type, f); if (type === 'voiceschanged') setTimeout(() => f({ type })); }
    get onvoiceschanged() { return this.voicesHandler; }
    set onvoiceschanged(f: any) { this.voicesHandler = f; if (typeof f === 'function') setTimeout(() => f.call(this, { type: 'voiceschanged' })); }
  }
  define('speechSynthesis', new Synth());
  define('SpeechSynthesisUtterance', Utterance);

  // Media files by name
  const mediaSrc = (src: any) => {
    const s = String(src);
    if (!s || /^(?:[a-z][a-z0-9+.-]*:|\/|#)/i.test(s)) return s;
    let name = s;
    try { name = decodeURIComponent(s); } catch { /* a % in the name */ }
    return cfg.media[0] + encodeURIComponent(name) + cfg.media[1];
  };
  for (const proto of [HTMLMediaElement.prototype, HTMLImageElement.prototype]) {
    const src = Object.getOwnPropertyDescriptor(proto, 'src');
    if (src?.set) Object.defineProperty(proto, 'src', { ...src, set(v) { src.set!.call(this, mediaSrc(v)); } });
  }
  const setAttribute = Element.prototype.setAttribute;
  for (const proto of [HTMLMediaElement.prototype, HTMLImageElement.prototype]) {
    proto.setAttribute = function (name: string, value: string) { setAttribute.call(this, name, name.toLowerCase() === 'src' ? mediaSrc(value) : value); };
  }
  const RealAudio = win.Audio;
  const CardAudio = function (src?: any) { return src === undefined ? new RealAudio() : new RealAudio(mediaSrc(src)); };
  CardAudio.prototype = RealAudio.prototype;
  define('Audio', CardAudio);
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () { return mayPlay() ? play.call(this) : Promise.resolve(); };
  document.addEventListener('play', e => { if (!mayPlay()) (e.target as HTMLMediaElement).pause(); }, true);

  // Anki's own
  const pycmd = (command: any) => {
    const [name, side, index] = String(command).split(':');
    if (name === 'ans' || name === 'showans') send({ type: 'tap' });
    else if (name === 'replay') send({ type: 'play', i: -1, side: cfg.side });
    else if (name === 'play') send({ type: 'play', i: Number(index) || 0, side });
    return false;
  };
  define('pycmd', pycmd);
  define('bridgeCommand', pycmd);
  const hooks: Record<string, any[]> = { onUpdateHook: [], onShownHook: [] };
  define('onUpdateHook', hooks.onUpdateHook);
  define('onShownHook', hooks.onShownHook);
  window.addEventListener('load', () => {
    for (const f of [...hooks.onUpdateHook, ...hooks.onShownHook]) { try { f(); } catch (e) { console.error(e); } }
  });

  window.addEventListener('message', e => {
    if (e.source !== parent || e.data?.ankiCard !== cfg.id) return;
    if (e.data.type === 'said' && e.data.key === key) said();
    else if (e.data.type === 'muted') {
      muted = !!e.data.on;
      if (muted) document.querySelectorAll<HTMLMediaElement>('audio,video').forEach(m => m.pause());
    }
  });
}
/* eslint-enable @typescript-eslint/no-explicit-any */

/** The <script> for a card's frame; `media` is what goes before and after a media file's name. */
export function cardRuntime(cfg: { id: string; side: 'q' | 'a'; muted: boolean; media: [string, string] }): string {
  return `<script>(${runtime.toString()})(${json({ ...cfg, stores })});</script>`;
}
