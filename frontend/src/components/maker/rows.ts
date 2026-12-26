import type { MakerRow } from '../../api';

/** `orig` is the loaded term/definition, so untouched notes aren't written back (that would drop their formatting);
 *  `html` their fields as stored, sent as they are when an untouched note has to go along anyway. */
export type Row = MakerRow & { key: string; orig?: string; html?: [string, string] };

let nextKey = 0;
export const newRow = (r: Partial<Omit<Row, "key">> = {}): Row => ({ key: `r${nextKey++}`, term: '', definition: '', ...r });

/** One pasted line becomes a row: split on the first tab, else ';', else ','. Empty lines are skipped. */
export function parsePaste(text: string): [string, string][] {
  return text.split('\n').map(l => l.trim()).filter(Boolean).flatMap(line => {
    const sep = ['\t', ';', ','].find(s => line.includes(s));
    if (!sep) return [];
    const i = line.indexOf(sep);
    return [[line.slice(0, i).trim(), line.slice(i + 1).trim()] as [string, string]];
  });
}
/** Vocabulary as typed: no capital letter, autocorrect or spell check from the phone's keyboard. */
export const plainTyping = { autoCapitalize: 'none', autoCorrect: 'off', spellCheck: false } as const;
