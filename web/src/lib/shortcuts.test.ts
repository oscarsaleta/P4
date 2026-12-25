import { describe, expect, it } from 'vitest';
import { resolveShortcut, type KeyboardEventLike } from './shortcuts';

function evt(overrides: Partial<KeyboardEventLike>): KeyboardEventLike {
  return {
    key: '',
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    target: { tagName: 'BODY', isContentEditable: false },
    ...overrides,
  };
}

describe('resolveShortcut', () => {
  it('resolves navigation, tool, undo, and help shortcuts', () => {
    expect(resolveShortcut(evt({ key: 'r' }))).toBe('reset_view');
    expect(resolveShortcut(evt({ key: 'R' }))).toBe('reset_view');
    expect(resolveShortcut(evt({ key: 'a' }))).toBe('auto_portrait');
    expect(resolveShortcut(evt({ key: 'f' }))).toBe('toggle_field');
    expect(resolveShortcut(evt({ key: '?' }))).toBe('help');
    expect(resolveShortcut(evt({ key: 'Escape' }))).toBe('escape');
    expect(resolveShortcut(evt({ key: 'z', ctrlKey: true }))).toBe('undo');
    expect(resolveShortcut(evt({ key: 'Z', metaKey: true }))).toBe('undo');
    expect(resolveShortcut(evt({ key: 'z', ctrlKey: true, shiftKey: true }))).toBeNull();
    expect(resolveShortcut(evt({ key: '1' }))).toBe('tool:pan');
    expect(resolveShortcut(evt({ key: '2' }))).toBe('tool:orbit_fwd');
    expect(resolveShortcut(evt({ key: '3' }))).toBe('tool:orbit_bwd');
    expect(resolveShortcut(evt({ key: '4' }))).toBe('tool:orbit_both');
    expect(resolveShortcut(evt({ key: '5' }))).toBe('tool:pick_sep');
    expect(resolveShortcut(evt({ key: '6' }))).toBe('tool:pick_lc');
  });

  it('ignores non-Escape keys while focused in editable controls', () => {
    expect(resolveShortcut(evt({ key: 'r', target: { tagName: 'INPUT' } }))).toBeNull();
    expect(resolveShortcut(evt({ key: '2', target: { tagName: 'TEXTAREA' } }))).toBeNull();
    expect(resolveShortcut(evt({ key: 'f', target: { tagName: 'SELECT' } }))).toBeNull();
    expect(
      resolveShortcut(evt({ key: 'z', ctrlKey: true, target: { tagName: 'INPUT' } })),
    ).toBeNull();
    expect(
      resolveShortcut(evt({ key: 'a', target: { tagName: 'DIV', isContentEditable: true } })),
    ).toBeNull();
    expect(resolveShortcut(evt({ key: 'Escape', target: { tagName: 'INPUT' } }))).toBe('escape');
  });
});
