/** Safari doesn't read CSS variables in SVG attributes (fill="var(--accent)"), so charts and
 *  rings would turn black there. This puts the variables' current values in instead. */
export function cssColor(value: string): string {
  if (typeof document === 'undefined' || !value.includes('var(')) return value;
  const style = getComputedStyle(document.documentElement);
  return value.replace(/var\((--[\w-]+)\)/g, (_m, name: string) => style.getPropertyValue(name).trim() || 'currentColor');
}
