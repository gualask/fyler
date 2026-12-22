import assert from 'node:assert/strict';
import { afterEach, beforeEach, test, vi } from 'vitest';

import { uncoveredDrag } from './file-drag.hook';
import { openModal } from './open-modals';

beforeEach(() => {
    vi.stubGlobal('document', new EventTarget());
});
afterEach(() => {
    vi.unstubAllGlobals();
});

test('files dragged or dropped over a dialog look as if they had left', () => {
    const over = { type: 'over' };
    const drop = { type: 'drop', paths: ['/tmp/scan.pdf'] };
    const closeDialog = openModal({ onKeyDown: () => undefined });

    assert.deepEqual(uncoveredDrag(over), { type: 'leave' });
    assert.deepEqual(uncoveredDrag(drop), { type: 'leave' });

    closeDialog();
    assert.equal(uncoveredDrag(over), over);
    assert.equal(uncoveredDrag(drop), drop);
});
