import type { MakerRow } from '../../api';

export type Row = MakerRow & { key: string };

let nextKey = 0;
export const newRow = (r: Partial<MakerRow> = {}): Row => ({ key: `r${nextKey++}`, term: '', definition: '', ...r });

/** One pasted line becomes a row: split on the first tab, else ';', else ','. Empty lines are skipped. */
export function parsePaste(text: string): [string, string][] {
  return text.split('\n').map(l => l.trim()).filter(Boolean).flatMap(line => {
    const sep = ['\t', ';', ','].find(s => line.includes(s));
    if (!sep) return [];
    const i = line.indexOf(sep);
    return [[line.slice(0, i).trim(), line.slice(i + 1).trim()] as [string, string]];
  });
}
