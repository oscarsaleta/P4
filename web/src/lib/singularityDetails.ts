export type SectorCode = 'H' | 'E' | 'P';

/** Map a sector label (`"hyperbolic" | "elliptic" | "parabolic"`) to its single-letter badge code. */
export function sectorBadgeCode(sector: string): SectorCode {
  switch (sector.trim().toLowerCase()) {
    case 'hyperbolic':
    case 'hyp':
    case 'h':
      return 'H';
    case 'elliptic':
    case 'ell':
    case 'e':
      return 'E';
    default:
      return 'P';
  }
}

/** Format a counterclockwise sector sequence as space-separated badge codes (e.g. `"H E H P"`). */
export function formatSectorSequence(sectors: string[] | null | undefined): string {
  if (!sectors || sectors.length === 0) return '';
  return sectors.map(sectorBadgeCode).join(' ');
}

/** Format a descriptive tooltip listing the counterclockwise sector classification. */
export function formatSectorTooltip(sectors: string[] | null | undefined): string {
  if (!sectors || sectors.length === 0) return '';
  const labels = sectors.map((s) => s.trim().toLowerCase());
  return `Counterclockwise sectors (${labels.length}): ${labels.join(', ')}`;
}
