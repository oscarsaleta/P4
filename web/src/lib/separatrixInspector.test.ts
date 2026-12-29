import { describe, expect, it } from 'vitest';
import {
  branchSwatchColor,
  findSelectedSeparatrixIndex,
  formatBranchKind,
  formatEpsilonInput,
  formatStopReason,
  hasSeparatrixBranchesKind,
  nextBranchIndex,
  parseEpsilonInput,
} from './separatrixInspector';
import { defaultPalette, type OrbitDto } from './types';

function makeSep(singIndex: number | null, branchIndex: number | null): OrbitDto {
  return {
    segments: [],
    crossings: [],
    stop_reason: 'max_points',
    sing_index: singIndex,
    branch_index: branchIndex,
  };
}

describe('separatrixInspector helpers', () => {
  it('detects singularity kinds with separatrix branches', () => {
    expect(hasSeparatrixBranchesKind('saddle')).toBe(true);
    expect(hasSeparatrixBranchesKind('semi_elementary')).toBe(true);
    expect(hasSeparatrixBranchesKind('non_elementary')).toBe(true);
    expect(hasSeparatrixBranchesKind('node')).toBe(false);
    expect(hasSeparatrixBranchesKind('center')).toBe(false);
    expect(hasSeparatrixBranchesKind('pseudo_equilibrium')).toBe(false);
  });

  it('parses decimal and scientific epsilon inputs', () => {
    expect(parseEpsilonInput('0.01')).toBeCloseTo(0.01);
    expect(parseEpsilonInput('1e-5')).toBeCloseTo(1e-5);
    expect(parseEpsilonInput(' 2.5E-2 ')).toBeCloseTo(0.025);
    expect(parseEpsilonInput('')).toBeNull();
    expect(parseEpsilonInput('0')).toBeNull();
    expect(parseEpsilonInput('-0.01')).toBeNull();
    expect(parseEpsilonInput('abc')).toBeNull();
    expect(parseEpsilonInput('Infinity')).toBeNull();
  });

  it('formats epsilon cleanly', () => {
    expect(formatEpsilonInput(0.01)).toBe('0.01');
    expect(formatEpsilonInput(0.15)).toBe('0.15');
    expect(formatEpsilonInput(1e-5)).toBe('1e-5');
    expect(formatEpsilonInput(0)).toBe('0.01');
  });

  it('finds selected separatrix trace index', () => {
    const seps = [makeSep(0, 0), makeSep(0, 1), makeSep(2, 0)];
    expect(findSelectedSeparatrixIndex(seps, 0, 1)).toBe(1);
    expect(findSelectedSeparatrixIndex(seps, 2, 0)).toBe(2);
    expect(findSelectedSeparatrixIndex(seps, 2, 1)).toBeNull();
    expect(findSelectedSeparatrixIndex(seps, null, 0)).toBeNull();
  });

  it('cycles nextBranchIndex cleanly', () => {
    expect(nextBranchIndex(null, 0)).toBeNull();
    expect(nextBranchIndex(null, 3)).toBe(0);
    expect(nextBranchIndex(0, 3)).toBe(1);
    expect(nextBranchIndex(2, 3)).toBe(0);
    expect(nextBranchIndex(9, 3)).toBe(0);
  });

  it('formats branch kinds and stop reasons', () => {
    expect(formatBranchKind('center_stable')).toBe('center-stable');
    expect(formatBranchKind('center_unstable')).toBe('center-unstable');
    expect(formatStopReason('max_points')).toBe('max pts');
    expect(formatStopReason('hit_infinity')).toBe('hit ∞');
    expect(formatStopReason(null)).toBe('—');
  });

  it('picks palette swatch colors with selected highlight', () => {
    const pal = defaultPalette();
    expect(branchSwatchColor('stable', pal, true)).toBe(pal.selected_sep);
    expect(branchSwatchColor('stable', pal, false)).toBe(pal.sep_stable);
    expect(branchSwatchColor('unstable', pal, false)).toBe(pal.sep_unstable);
    expect(branchSwatchColor('center_stable', pal, false)).toBe(pal.sep_center_stable);
    expect(branchSwatchColor('center_unstable', pal, false)).toBe(pal.sep_center_unstable);
  });
});
