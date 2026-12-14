import { useEffect, useRef, useState } from 'react';
import { ChevronDown } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import FlashcardsIcon  from '../../assets/icons/brand-flashcards.svg?react';
import LearnIcon       from '../../assets/icons/brand-learn.svg?react';
import WriteIcon       from '../../assets/icons/brand-write.svg?react';
import TestIcon       from '../../assets/icons/brand-test.svg?react';
import BlocksIcon     from '../../assets/icons/brand-blocks.svg?react';
import BlastIcon      from '../../assets/icons/brand-blast.svg?react';
import MatchIcon      from '../../assets/icons/brand-match.svg?react';

export type StudyMode = 'flashcards' | 'learn' | 'write' | 'test' | 'blocks' | 'blast' | 'match';

export const MODES: { id: StudyMode; labelKey: string; Icon: typeof FlashcardsIcon; active: boolean }[] = [
  { id: 'flashcards', labelKey: 'quizlet.mode.flashcards', Icon: FlashcardsIcon, active: true },
  { id: 'learn',      labelKey: 'quizlet.mode.learn', Icon: LearnIcon,      active: true },
  { id: 'test',       labelKey: 'quizlet.mode.test',     Icon: TestIcon,       active: true },
  { id: 'blocks',     labelKey: 'quizlet.mode.blocks',     Icon: BlocksIcon,     active: true },
  { id: 'blast',      labelKey: 'quizlet.mode.blast',     Icon: BlastIcon,      active: true },
  { id: 'match',      labelKey: 'quizlet.mode.match',     Icon: MatchIcon,      active: true },
];

// desktop: 3-col grid, icon left + label right
// mobile: rendered separately below progress bar as 2-col grid, icon+label stacked
/** Learn and Write share one tile; the chevron on its right switches between them. */
const LEARN_VARIANTS = {
  learn: { labelKey: 'quizlet.mode.learn', Icon: LearnIcon },
  write: { labelKey: 'quizlet.mode.write', Icon: WriteIcon },
} as const;

/** On a phone, above an Anki deck: one row of chips that scrolls sideways, Learn and Write
 *  side by side. `exclude` leaves modes out (Flashcards on Anki decks: Anki itself is that). */
export function ModeChips({ onModeClick, exclude = [] }: { onModeClick: (id: StudyMode) => void; exclude?: StudyMode[] }) {
  const { t } = useTranslation();
  const items: { id: StudyMode; labelKey: string; Icon: typeof FlashcardsIcon }[] = [
    ...MODES.filter(m => m.active && m.id !== 'learn').map(({ id, labelKey, Icon }) => ({ id, labelKey, Icon })),
    { id: 'learn' as StudyMode, ...LEARN_VARIANTS.learn }, { id: 'write' as StudyMode, ...LEARN_VARIANTS.write },
  ].filter(m => !exclude.includes(m.id))
    .sort((a, b) => ORDER.indexOf(a.id) - ORDER.indexOf(b.id));
  return (
    <div className="chip-row">
      {items.map(({ id, labelKey, Icon }) => (
        <button key={id} className="chip" onClick={() => onModeClick(id)}>
          <Icon className="w-5 h-5 shrink-0" style={{ color: 'rgba(var(--accent-rgb), 0.55)' }} />
          {t(labelKey)}
        </button>
      ))}
    </div>
  );
}
const ORDER: StudyMode[] = ['learn', 'write', 'test', 'match', 'blocks', 'blast', 'flashcards'];

export function ModeGrid({ mobile = false, activeMode = 'flashcards', onModeClick, exclude = [] }: { mobile?: boolean; activeMode?: StudyMode | null; onModeClick?: (id: StudyMode) => void; exclude?: StudyMode[] }) {
  const { t } = useTranslation();
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onDown = (e: PointerEvent) => { if (!menuRef.current?.contains(e.target as Node)) setMenuOpen(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setMenuOpen(false); };
    window.addEventListener('pointerdown', onDown);
    window.addEventListener('keydown', onKey);
    return () => { window.removeEventListener('pointerdown', onDown); window.removeEventListener('keydown', onKey); };
  }, [menuOpen]);

  const tileClass = (isCurrent: boolean, active = true) => `rounded-lg font-medium transition-colors ${
    mobile
      ? 'flex flex-col items-center justify-center gap-1.5 py-4 px-2 text-xs'
      : 'flex items-center gap-3 px-4 py-3 text-sm'
  } ${
    !active
      ? 'bg-(--bg-secondary) text-(--text-secondary) opacity-40 cursor-not-allowed'
      : isCurrent
      ? 'bg-(--accent)/10 text-(--accent)'
      : 'bg-(--bg-secondary) text-(--text-secondary) hover:bg-(--bg-tertiary) hover:text-white'
  }`;
  const iconClass = mobile ? 'w-8 h-8' : 'w-6 h-6';
  const iconStyle = { color: 'rgba(var(--accent-rgb), 0.55)' };

  return (
    <div className={mobile ? 'grid grid-cols-2 gap-2' : 'grid grid-cols-3 gap-2'}>
      {MODES.filter(m => !exclude.includes(m.id)).map(({ id, labelKey, Icon, active }) => {
        if (id === 'learn') {
          const shown = activeMode === 'write' ? 'write' : 'learn';
          const other = shown === 'learn' ? 'write' : 'learn';
          const { labelKey: shownLabel, Icon: ShownIcon } = LEARN_VARIANTS[shown];
          const { labelKey: otherLabel, Icon: OtherIcon } = LEARN_VARIANTS[other];
          const isCurrent = activeMode === 'learn' || activeMode === 'write';
          return (
            <div key={id} ref={menuRef} className="relative">
              <button onClick={() => onModeClick?.(shown)} className={`${tileClass(isCurrent)} w-full h-full ${mobile ? '' : 'pr-11'}`}>
                <ShownIcon className={iconClass} style={iconStyle} />
                {t(shownLabel)}
              </button>
              <button
                onClick={() => setMenuOpen(o => !o)}
                aria-label={t('quizlet.moreLearnModes')} aria-expanded={menuOpen}
                className={`absolute ${mobile ? 'top-1.5 right-1.5' : 'top-1/2 -translate-y-1/2 right-2'} w-7 h-7 rounded-md flex items-center justify-center transition-colors ${
                  isCurrent ? 'text-(--accent) hover:bg-(--accent)/15' : 'text-(--text-secondary) hover:text-white hover:bg-white/10'}`}>
                <ChevronDown className={`w-4 h-4 transition-transform ${menuOpen ? 'rotate-180' : ''}`} />
              </button>
              {menuOpen && (
                <div className="mode-menu-in absolute z-30 left-0 right-0 top-full mt-1.5 rounded-lg bg-(--bg-secondary) border border-white/8 shadow-xl p-1">
                  <button onClick={() => { setMenuOpen(false); onModeClick?.(other); }}
                    className="w-full flex items-center gap-3 px-3 py-2.5 rounded-md text-sm font-medium text-(--text-secondary) hover:bg-(--bg-tertiary) hover:text-white transition-colors">
                    <OtherIcon className="w-5 h-5" style={iconStyle} />
                    <span className="flex-1 text-left">{t(otherLabel)}</span>
                    {other === 'write' && <span className="text-[11px] text-(--text-secondary)">{t('quizlet.typeEveryAnswer')}</span>}
                  </button>
                </div>
              )}
            </div>
          );
        }
        const isCurrent = id === activeMode;
        return (
          <button
            key={id}
            disabled={!active}
            onClick={active ? () => onModeClick?.(id) : undefined}
            title={active ? undefined : t('quizlet.comingSoon')}
            className={tileClass(isCurrent, active)}
          >
            <Icon className={iconClass} style={active ? iconStyle : undefined} />
            {t(labelKey)}
          </button>
        );
      })}
    </div>
  );
}
