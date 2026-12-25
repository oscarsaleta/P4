export type ShortcutAction =
  | 'reset_view'
  | 'undo'
  | 'auto_portrait'
  | 'toggle_field'
  | 'escape'
  | 'help'
  | 'tool:pan'
  | 'tool:orbit_fwd'
  | 'tool:orbit_bwd'
  | 'tool:orbit_both'
  | 'tool:pick_sep'
  | 'tool:pick_lc';

export interface KeyboardEventLike {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  target?: { tagName?: string; isContentEditable?: boolean } | null;
}

function isEditableTarget(target: KeyboardEventLike['target']): boolean {
  if (!target) return false;
  if (target.isContentEditable) return true;
  const tag = (target.tagName ?? '').toUpperCase();
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
}

/**
 * Resolve a keyboard shortcut event into an app action.
 * Ignores shortcuts while typing inside form inputs (except `Escape`).
 */
export function resolveShortcut(e: KeyboardEventLike): ShortcutAction | null {
  if (e.key === 'Escape') {
    return 'escape';
  }
  if (isEditableTarget(e.target)) {
    return null;
  }
  if (e.altKey) {
    return null;
  }
  if ((e.metaKey || e.ctrlKey) && !e.shiftKey && e.key.toLowerCase() === 'z') {
    return 'undo';
  }
  if (e.metaKey || e.ctrlKey) {
    return null;
  }
  switch (e.key) {
    case 'r':
    case 'R':
      return 'reset_view';
    case 'a':
    case 'A':
      return 'auto_portrait';
    case 'f':
    case 'F':
      return 'toggle_field';
    case '?':
      return 'help';
    case '1':
      return 'tool:pan';
    case '2':
      return 'tool:orbit_fwd';
    case '3':
      return 'tool:orbit_bwd';
    case '4':
      return 'tool:orbit_both';
    case '5':
      return 'tool:pick_sep';
    case '6':
      return 'tool:pick_lc';
    default:
      return null;
  }
}
