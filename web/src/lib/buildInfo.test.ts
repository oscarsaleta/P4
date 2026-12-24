import { describe, expect, it } from 'vitest';
import { formatBuildTooltip, formatCommitTimestamp, hasBuildInfo } from './buildInfo';

describe('hasBuildInfo', () => {
  it('returns true when sha, timestamp, or both are present', () => {
    expect(hasBuildInfo({ commitSha: 'abc1234', commitTimestamp: '2026-12-25T00:22:16+01:00' })).toBe(true);
    expect(hasBuildInfo({ commitSha: 'abc1234', commitTimestamp: '' })).toBe(true);
    expect(hasBuildInfo({ commitSha: '', commitTimestamp: '2026-12-25T00:22:16+01:00' })).toBe(true);
  });

  it('returns false when both fields are empty or whitespace', () => {
    expect(hasBuildInfo({ commitSha: '', commitTimestamp: '' })).toBe(false);
    expect(hasBuildInfo({ commitSha: '   ', commitTimestamp: '\t\n' })).toBe(false);
  });
});

describe('formatCommitTimestamp', () => {
  it('formats ISO timestamps with timezone offset deterministically in UTC', () => {
    const formatted = formatCommitTimestamp('2026-12-25T00:22:16+01:00', {
      locale: 'en-US',
      timeZone: 'UTC',
    });
    expect(formatted).toContain('Dec 24, 2026');
    expect(formatted).toContain('23:22:16');
    expect(formatted).toContain('UTC');
  });

  it('formats UTC ISO timestamps', () => {
    const formatted = formatCommitTimestamp('2026-12-25T12:34:56Z', {
      locale: 'en-US',
      timeZone: 'UTC',
    });
    expect(formatted).toContain('Dec 25, 2026');
    expect(formatted).toContain('12:34:56');
    expect(formatted).toContain('UTC');
  });

  it('returns empty string for empty or whitespace input', () => {
    expect(formatCommitTimestamp('')).toBe('');
    expect(formatCommitTimestamp('   ')).toBe('');
  });

  it('falls back to trimmed input when timestamp is unparseable', () => {
    expect(formatCommitTimestamp('  not-a-date  ')).toBe('not-a-date');
  });
});

describe('formatBuildTooltip', () => {
  const opts = { locale: 'en-US', timeZone: 'UTC' };

  it('formats both commit sha and timestamp', () => {
    const tooltip = formatBuildTooltip(
      { commitSha: 'cff4668b', commitTimestamp: '2026-12-25T00:22:16+01:00' },
      opts,
    );
    expect(tooltip).toMatch(/^Commit cff4668b · Dec 24, 2026.*23:22:16.*UTC$/);
  });

  it('formats sha only', () => {
    expect(formatBuildTooltip({ commitSha: 'cff4668b', commitTimestamp: '' }, opts)).toBe(
      'Commit cff4668b',
    );
  });

  it('formats timestamp only', () => {
    const tooltip = formatBuildTooltip(
      { commitSha: '', commitTimestamp: '2026-12-25T00:22:16+01:00' },
      opts,
    );
    expect(tooltip).toMatch(/^Dec 24, 2026.*23:22:16.*UTC$/);
  });

  it('returns null when empty', () => {
    expect(formatBuildTooltip({ commitSha: '', commitTimestamp: '' }, opts)).toBeNull();
    expect(formatBuildTooltip({ commitSha: '  ', commitTimestamp: ' ' }, opts)).toBeNull();
  });
});
