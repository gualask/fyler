import assert from 'node:assert/strict';
import { afterEach, beforeEach, test, vi } from 'vitest';

import { isModalOpen, openModal } from './open-modals';

beforeEach(() => {
    vi.stubGlobal('document', new EventTarget());
});
afterEach(() => {
    vi.unstubAllGlobals();
});

function pressKey() {
    document.dispatchEvent(new Event('keydown'));
}

test('a key reaches only the dialog on top, also when it closes it', () => {
    const received: string[] = [];
    const closeBelow = openModal({ onKeyDown: () => received.push('below') });
    const closeAbove = openModal({
        onKeyDown: () => {
            received.push('above');
            closeAbove();
        },
    });

    pressKey();
    assert.deepEqual(received, ['above']);

    pressKey();
    assert.deepEqual(received, ['above', 'below']);

    closeBelow();
    pressKey();
    assert.deepEqual(received, ['above', 'below']);
});

test('the window is covered until the last dialog closes, whatever the order', () => {
    assert.equal(isModalOpen(), false);

    const closeBelow = openModal({ onKeyDown: () => undefined });
    const closeAbove = openModal({ onKeyDown: () => undefined });

    assert.equal(closeBelow(), false);
    assert.equal(isModalOpen(), true);
    assert.equal(closeAbove(), true);
    assert.equal(isModalOpen(), false);
});
