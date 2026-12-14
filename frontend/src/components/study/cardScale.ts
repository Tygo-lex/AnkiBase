/** How large cards are shown (Settings → Studying), per device. Phones start a size up:
 *  Anki's 20px reads small on a phone held at arm's length. */
const KEY = 'ankibase.cardScale';
export const CARD_SCALES = [1, 1.15, 1.3, 1.5] as const;

export function cardScale(): number {
  const saved = Number(localStorage.getItem(KEY));
  if (CARD_SCALES.includes(saved as typeof CARD_SCALES[number])) return saved;
  return window.matchMedia?.('(max-width: 639px)').matches ? 1.3 : 1;
}

export function setCardScale(scale: number) {
  localStorage.setItem(KEY, String(scale));
}
