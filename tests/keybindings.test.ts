import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  bindingUsesModifier,
  DEFAULT_KEYBINDINGS,
  formatBinding,
  matchesBinding,
  matchesBindingCode,
  normalizeKeybindings,
  serializeEventToBinding
} from '../src/lib/keybindings.ts';

const kbEvent = (overrides: Partial<KeyboardEvent>): KeyboardEvent =>
  ({
    code: '',
    key: '',
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    ...overrides
  }) as KeyboardEvent;

describe('keybindings', () => {
  it('normalizes valid overrides and rejects empty or oversized values', () => {
    const res = normalizeKeybindings({
      ptzUp: ' ArrowUp ',
      snapshot: '',
      record: 'X'.repeat(40),
      talk: 123
    });
    assert.equal(res.ptzUp, 'ArrowUp');
    assert.equal(res.snapshot, DEFAULT_KEYBINDINGS.snapshot);
    assert.equal(res.record, DEFAULT_KEYBINDINGS.record);
    assert.equal(res.talk, DEFAULT_KEYBINDINGS.talk);
  });

  it('formats codes and modifiers into readable labels', () => {
    assert.equal(formatBinding('KeyW'), 'W');
    assert.equal(formatBinding('Ctrl+KeyS'), 'Ctrl + S');
    assert.equal(formatBinding('Digit4'), '4');
    assert.equal(formatBinding('BracketLeft'), '[');
    assert.equal(formatBinding(''), '—');
  });

  it('matches codes, Equal/Minus key fallbacks, and exact modifier flags', () => {
    assert.equal(matchesBinding(kbEvent({ code: 'KeyW' }), 'KeyW'), true);
    assert.equal(matchesBinding(kbEvent({ code: 'KeyW', ctrlKey: true }), 'KeyW'), false);
    assert.equal(matchesBinding(kbEvent({ code: 'KeyS', ctrlKey: true }), 'Ctrl+KeyS'), true);
    assert.equal(matchesBinding(kbEvent({ code: 'KeyS', metaKey: true }), 'KeyS'), false);
    assert.equal(matchesBinding(kbEvent({ code: 'NumpadAdd', key: '+' }), 'Equal'), true);
    assert.equal(matchesBinding(kbEvent({ code: 'Equal', key: '+', shiftKey: true }), 'Equal'), true);
    assert.equal(matchesBinding(kbEvent({ code: 'IntlRo', key: '_' }), 'Minus'), true);
    assert.equal(matchesBinding(kbEvent({ code: 'Minus', key: '_', shiftKey: true }), 'Minus'), true);
    assert.equal(matchesBindingCode(kbEvent({ code: 'KeyW', shiftKey: true }), 'KeyW'), true);
    assert.equal(bindingUsesModifier(kbEvent({ key: 'Control' }), 'Ctrl+KeyW'), true);
    assert.equal(bindingUsesModifier(kbEvent({ key: 'Shift' }), 'KeyW'), false);
  });

  it('serializes bindings and blocks reserved or meta-modified keys', () => {
    assert.equal(serializeEventToBinding(kbEvent({ code: 'KeyK', ctrlKey: true, shiftKey: true })), 'Ctrl+Shift+KeyK');
    assert.equal(serializeEventToBinding(kbEvent({ code: 'Escape' })), null);
    assert.equal(serializeEventToBinding(kbEvent({ code: 'Digit1' })), null);
    assert.equal(serializeEventToBinding(kbEvent({ code: 'KeyK', metaKey: true })), null);
  });
});
