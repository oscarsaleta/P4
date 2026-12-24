export interface BuildInfo {
  commitSha: string;
  commitTimestamp: string;
}

export const BUILD_INFO: BuildInfo = {
  commitSha: typeof __P4_COMMIT_SHA__ === 'string' ? __P4_COMMIT_SHA__.trim() : '',
  commitTimestamp:
    typeof __P4_COMMIT_TIMESTAMP__ === 'string' ? __P4_COMMIT_TIMESTAMP__.trim() : '',
};

export function hasBuildInfo(info: BuildInfo): boolean {
  return Boolean(info.commitSha.trim() || info.commitTimestamp.trim());
}

export function formatCommitTimestamp(
  iso: string,
  options?: { locale?: string; timeZone?: string },
): string {
  const trimmed = iso.trim();
  if (!trimmed) return '';
  const date = new Date(trimmed);
  if (Number.isNaN(date.getTime())) return trimmed;
  return new Intl.DateTimeFormat(options?.locale, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
    timeZoneName: 'short',
    ...(options?.timeZone ? { timeZone: options.timeZone } : {}),
  }).format(date);
}

export function formatBuildTooltip(
  info: BuildInfo,
  options?: { locale?: string; timeZone?: string },
): string | null {
  const parts: string[] = [];
  const sha = info.commitSha.trim();
  if (sha) {
    parts.push(`Commit ${sha}`);
  }
  const timestamp = formatCommitTimestamp(info.commitTimestamp, options);
  if (timestamp) {
    parts.push(timestamp);
  }
  return parts.length > 0 ? parts.join(' · ') : null;
}
