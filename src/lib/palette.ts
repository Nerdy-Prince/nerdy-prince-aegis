// Fuzzy filtering for the command palette. Pure and unit tested.

export interface PaletteItem {
  id: string;
  label: string;
  group: string;
  hint?: string;
  keywords?: string[];
  run: () => void;
  disabled?: boolean;
}

function score(item: PaletteItem, needle: string): number {
  const haystack = [item.label, ...(item.keywords ?? []), item.group].join(" ").toLowerCase();
  const label = item.label.toLowerCase();

  if (label.startsWith(needle)) return 0;
  if (label.includes(needle)) return 1;
  if (haystack.includes(needle)) return 2;

  // Subsequence match, e.g. "sys tun" → "System Tunnel".
  let index = 0;
  for (const character of needle) {
    const found = haystack.indexOf(character, index);
    if (found === -1) return Number.POSITIVE_INFINITY;
    index = found + 1;
  }
  return 10;
}

/** Filter and rank items for a query. Empty query preserves the original order. */
export function filterItems(items: PaletteItem[], query: string): PaletteItem[] {
  const needle = query.trim().toLowerCase();
  if (needle.length === 0) return items;

  return items
    .map((item, order) => ({ item, order, rank: score(item, needle) }))
    .filter((entry) => Number.isFinite(entry.rank))
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .map((entry) => entry.item);
}
