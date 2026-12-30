import { describe, expect, it } from 'vitest';
import {
  formatSectorSequence,
  formatSectorTooltip,
  sectorBadgeCode,
} from './singularityDetails';

describe('singularityDetails', () => {
  it('maps sector labels to single-letter badge codes', () => {
    expect(sectorBadgeCode('hyperbolic')).toBe('H');
    expect(sectorBadgeCode('HYP')).toBe('H');
    expect(sectorBadgeCode('elliptic')).toBe('E');
    expect(sectorBadgeCode('ELL')).toBe('E');
    expect(sectorBadgeCode('parabolic')).toBe('P');
    expect(sectorBadgeCode('PAR')).toBe('P');
  });

  it('formats sector sequences and tooltips cleanly', () => {
    expect(formatSectorSequence(null)).toBe('');
    expect(formatSectorSequence([])).toBe('');
    expect(formatSectorSequence(['hyperbolic', 'elliptic', 'parabolic'])).toBe('H E P');
    expect(formatSectorTooltip(['hyperbolic', 'elliptic', 'hyperbolic', 'elliptic'])).toBe(
      'Counterclockwise sectors (4): hyperbolic, elliptic, hyperbolic, elliptic',
    );
    expect(formatSectorTooltip(undefined)).toBe('');
  });
});
