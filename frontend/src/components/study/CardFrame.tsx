import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import i18n from 'i18next';
import { cardRuntime, cardStore } from './cardRuntime';
import { mediaUrl, mediaUrlParts } from './media';
import { isMuted, useMuted } from './mute';
import { cardScale } from './cardScale';
import { isAndroid, isIOS } from '../../native';

/**
 * Renders an Anki card the way Anki does — the note type's own HTML/CSS on a
 * `<body class="card nightMode">` — inside a sandboxed iframe:
 *  - deck CSS can't leak into the app (and the app's CSS can't break the card)
 *  - card scripts run, but in an opaque origin with no access to the app or its cookies
 *  - what those scripts expect of Anki (speech, storage, pycmd…) comes from cardRuntime.ts
 *  - media load from signed URLs; [anki:play] and [sound:] become play buttons, with the
 *    classes of Anki's own; MathJax when needed
 * The frame reports its height, taps (to reveal) and key presses back to the page.
 */

export interface FrameEvents {
  onTap?: () => void;
  onKey?: (e: { key: string; code: string; ctrl: boolean }) => void;
  onPlay?: (index: number, side: 'q' | 'a') => void;
  onPlayFile?: (file: string) => void;
  /** A script in the card speaks; call `done` when it has been said. */
  onSay?: (tag: { text: string; lang: string; voices: string[]; speed: number }, done: () => void) => void;
  onHush?: () => void;
}

function themeVars() {
  const cs = getComputedStyle(document.documentElement);
  const v = (n: string, d: string) => cs.getPropertyValue(n).trim() || d;
  const card = v('--bg-secondary', '#16213e');
  return { text: v('--text-primary', '#eee'), muted: v('--text-secondary', '#aaa'), accent: v('--accent', '#e94560'), surface: v('--bg-tertiary', '#0f3460'), dark: isDark(card) };
}

/** Light themes get Anki's day mode; `nightMode` would apply the deck's dark-mode colours on a light card. */
function isDark(color: string): boolean {
  const m = color.match(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i);
  if (!m) return true;
  const h = m[1].length === 3 ? [...m[1]].map(c => c + c).join('') : m[1];
  const [r, g, b] = [0, 2, 4].map(i => parseInt(h.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.5;
}

/** Classes Anki's phone apps put on <html>, which card templates style for (`.mobile .card`). */
function htmlClass(dark: boolean): string {
  const phone = window.matchMedia?.('(max-width: 639px)').matches;
  return [
    ...(isIOS ? ['mobile', 'ios', phone ? 'iphone' : 'ipad'] : isAndroid ? ['mobile', 'android'] : phone ? ['mobile'] : []),
    ...(dark ? ['nightMode', 'night_mode'] : []),
  ].join(' ');
}

/** The play button's icon: a ring with a triangle, drawn in the text colour. */
const PLAY_ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M10 8.5v7l5.5-3.5z" fill="currentColor" stroke="none"/></svg>';

const esc = (s: string) => s.replace(/[&"<>]/g, c => ({ '&': '&amp;', '"': '&quot;', '<': '&lt;', '>': '&gt;' }[c]!));


/** Point local media references (img/audio/video src, CSS url()) at the media endpoint. */
function rewriteMedia(html: string, token: string): string {
  const local = (u: string) => !/^(?:[a-z]+:|\/\/|#|\/)/i.test(u);
  return html
    .replace(/(<(?:img|audio|video|source)\b[^>]*?\ssrc\s*=\s*)(["'])(.*?)\2/gi, (m, pre, q, src) => (local(src) ? `${pre}${q}${esc(mediaUrl(decodeHtml(src), token))}${q}` : m))
    .replace(/url\(\s*(["']?)([^"')]+)\1\s*\)/gi, (m, q, src) => (local(src) ? `url(${q}${mediaUrl(src, token)}${q})` : m));
}

function decodeHtml(s: string) {
  return s.replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>');
}

const playButton = (what: string) =>
  `<button type="button" class="ab-play replay-button soundLink" ${what} aria-label="${esc(i18n.t('study.playAudio'))}">${PLAY_ICON}</button>`;

function buildDoc(html: string, css: string, token: string, frameId: string, side: 'q' | 'a'): string {
  const t = themeVars();
  const body = rewriteMedia(html, token)
    .replace(/\[anki:play:([qa]):(\d+)\]/g, (_m, s, i) => playButton(`data-play="${i}" data-side="${s}"`))
    .replace(/\[sound:([^\]]+)\]/gi, (_m, file) => playButton(`data-file="${esc(decodeHtml(file))}"`))
    .replace(/\[\[type:[^\]]+\]\]/g, `<input id="typeans" class="typeans" placeholder="${esc(i18n.t('study.typeAnswer'))}" autocomplete="off" spellcheck="false">`);
  const needsMath = /\\\(|\\\[|\$\$/.test(body);
  const night = t.dark ? 'rgba(255,255,255,.14)' : 'rgba(0,0,0,.12)';
  const base = `
    html,body{margin:0;padding:0;background:transparent}
    html{zoom:${cardScale()}}
    body{color:${t.text};font-family:-apple-system,system-ui,"Segoe UI",sans-serif;font-size:20px;line-height:1.5;text-align:center;padding:24px 20px;overflow-wrap:break-word;-webkit-text-size-adjust:100%;text-size-adjust:100%}
    body.nightMode{background-color:transparent;color:${t.text}}
    #qa{min-width:0;overflow-x:auto}
    img{max-width:100%;max-height:90vh;height:auto;border-radius:8px}
    video{max-width:100%;height:auto;border-radius:8px}
    ruby{ruby-position:over;line-height:normal}
    rt{font-size:.55em;line-height:1;opacity:.85}
    li{text-align:start}
    pre{text-align:left;white-space:pre-wrap}
    a{color:${t.accent}}
    hr,hr#answer{border:0;border-top:1px solid ${night};margin:20px 0}
    .cloze{font-weight:600;color:${t.dark ? '#8fb8ff' : '#1565c0'}}
    .nightMode .latex{filter:invert(100%)}
    .nightMode img.drawing{filter:invert(1) hue-rotate(180deg)}
    .drawing{zoom:50%}
    table{margin:0 auto;border-collapse:collapse}
    td,th{padding:4px 8px}
    .ab-play{display:inline-flex;align-items:center;justify-content:center;width:40px;height:40px;margin:2px 4px;padding:0;vertical-align:middle;border:0;border-radius:999px;background:transparent;color:inherit;cursor:pointer;-webkit-tap-highlight-color:transparent;opacity:.8}
    .ab-play svg{width:30px;height:30px;display:block}
    .ab-play:active{opacity:.5;transform:scale(.94)}
    @media (hover:hover){.ab-play:hover{color:${t.accent};opacity:1}}
    #typeans{font:inherit;font-size:18px;width:min(100%,420px);box-sizing:border-box;padding:10px 12px;border-radius:10px;border:1px solid ${t.dark ? 'rgba(255,255,255,.18)' : 'rgba(0,0,0,.18)'};background:${t.dark ? 'rgba(255,255,255,.06)' : 'rgba(255,255,255,.8)'};color:inherit;text-align:center;outline:none}
    #typeans:focus{border-color:${t.accent};box-shadow:0 0 0 3px ${t.accent}33}
    .typeGood{background:#afa;color:#000}.typeBad{background:#faa;color:#000}.typeMissed{background:#ccc;color:#000}
  `;
  const bridge = `
    (function(){
      var id=${JSON.stringify(frameId)};
      function send(m){m.ankiFrame=id;parent.postMessage(m,'*');}
      function size(){send({type:'h',h:Math.ceil(document.documentElement.getBoundingClientRect().height)});}
      new ResizeObserver(size).observe(document.body);
      window.addEventListener('load',size);
      document.addEventListener('click',function(e){
        var f=e.target.closest&&e.target.closest('[data-file]');
        if(f){e.preventDefault();send({type:'file',file:f.dataset.file});return;}
        var b=e.target.closest&&e.target.closest('[data-play]');
        if(b){e.preventDefault();send({type:'play',i:+b.dataset.play,side:b.dataset.side});return;}
        if(!(e.target.closest&&e.target.closest('a,input,button,textarea,select,summary,label,[onclick]')))send({type:'tap'});
      });
      document.addEventListener('keydown',function(e){
        var tag=(e.target&&e.target.tagName)||'';
        if(tag==='INPUT'||tag==='TEXTAREA'){if(e.key!=='Enter')return;}
        if([' ','Enter','1','2','3','4','r','R','z','Z','e','E','Escape'].indexOf(e.key)>=0)e.preventDefault();
        send({type:'key',key:e.key,code:e.code,ctrl:e.ctrlKey||e.metaKey});
      });
    })();`;
  const math = needsMath
    ? `<script>window.MathJax={tex:{inlineMath:[['\\\\(','\\\\)']],displayMath:[['\\\\[','\\\\]'],['$$','$$']]},svg:{fontCache:'global'}};</script>
       <script src="https://cdn.jsdelivr.net/npm/mathjax@3.2.2/es5/tex-svg.js" async></script>`
    : '';
  return `<!doctype html><html class="${htmlClass(t.dark)}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<base target="_blank">${cardRuntime({ id: frameId, side, muted: isMuted(), media: mediaUrlParts(token) })}<style>${base}</style><style>${rewriteMedia(css, token)}</style>${math}</head>
<body class="card${t.dark ? ' nightMode night_mode' : ''}" data-side="${side}"><div id="qa">${body}</div><script>${bridge}</script></body></html>`;
}

export function CardFrame({ html, css, token, side, events, minHeight = 220 }: {
  html: string; css: string; token: string; side: 'q' | 'a'; events: FrameEvents; minHeight?: number;
}) {
  const { t } = useTranslation();
  const frameId = useId();
  const ref = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(minHeight);
  const evRef = useRef(events);
  useEffect(() => { evRef.current = events; });
  const doc = useMemo(() => buildDoc(html, css, token, frameId, side), [html, css, token, frameId, side]);

  useEffect(() => {
    const onMsg = (e: MessageEvent) => {
      const m = e.data;
      if (!m || m.ankiFrame !== frameId || e.source !== ref.current?.contentWindow) return;
      if (m.type === 'h') setHeight(Math.max(minHeight, Math.min(m.h, 4000)));
      else if (m.type === 'tap') evRef.current.onTap?.();
      else if (m.type === 'key') evRef.current.onKey?.({ key: m.key, code: m.code, ctrl: !!m.ctrl });
      else if (m.type === 'file') evRef.current.onPlayFile?.(String(m.file));
      else if (m.type === 'store') cardStore(m.kind, m.key, m.value);
      else if (m.type === 'hush') evRef.current.onHush?.();
      else if (m.type === 'say') {
        const frame = ref.current?.contentWindow;
        evRef.current.onSay?.({ text: String(m.text), lang: String(m.lang), voices: m.voice ? [String(m.voice)] : [], speed: Number(m.rate) || 1 },
          () => frame?.postMessage({ ankiCard: frameId, type: 'said', key: m.key }, '*'));
      } else if (m.type === 'play') evRef.current.onPlay?.(m.i, m.side === 'a' ? 'a' : 'q');
    };
    window.addEventListener('message', onMsg);
    return () => window.removeEventListener('message', onMsg);
  }, [frameId, minHeight]);

  const muted = useMuted();
  useEffect(() => { ref.current?.contentWindow?.postMessage({ ankiCard: frameId, type: 'muted', on: muted }, '*'); }, [muted, frameId]);

  return (
    <iframe ref={ref} title={t('study.card')} srcDoc={doc} sandbox="allow-scripts allow-popups" allow="autoplay"
      className="w-full block border-0 transition-[height] duration-200 ease-out" style={{ height }} />
  );
}
