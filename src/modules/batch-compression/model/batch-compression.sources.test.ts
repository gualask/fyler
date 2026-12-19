import assert from 'node:assert/strict';
import { test } from 'vitest';

import { createBatchSources } from './batch-compression.sources';

test('preserves source metadata collected before a run', () => {
    const [picked] = createBatchSources(
        [
            {
                name: 'document.pdf',
                path: '/source/document.pdf',
                originalBytes: 42,
                originalDimensions: { width: 1200, height: 800 },
                pageCount: 7,
            },
        ],
        new Set(),
        () => 'document',
    );

    assert.deepEqual(picked.originalDimensions, { width: 1200, height: 800 });
    assert.equal(picked.pageCount, 7);
});
