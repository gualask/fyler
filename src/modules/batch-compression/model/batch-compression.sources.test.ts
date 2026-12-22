import assert from 'node:assert/strict';
import { test } from 'vitest';

import { INITIAL_BATCH_WORKSPACE, runnableSources } from './batch-compression.model';
import { createBatchSources, hasPreview } from './batch-compression.sources';
import type { BatchRefusal } from './batch-compression.types';

function picked(name: string, refusal?: BatchRefusal) {
    return { name, path: `/source/${name}`, originalBytes: 1_000, refusal };
}

test('preserves source metadata collected before a run', () => {
    const [source] = createBatchSources(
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

    assert.deepEqual(source.originalDimensions, { width: 1200, height: 800 });
    assert.equal(source.pageCount, 7);
});

test('a file refused when it is selected enters the list but not the run', () => {
    const sources = createBatchSources(
        [picked('locked.pdf', 'protectedPdf'), picked('scan.pdf')],
        new Set(),
        () => crypto.randomUUID(),
    );

    assert.deepEqual(
        sources.map(({ name, state }) => [name, state]),
        [
            ['locked.pdf', 'skipped'],
            ['scan.pdf', 'ready'],
        ],
    );
    assert.deepEqual(
        runnableSources({ ...INITIAL_BATCH_WORKSPACE, sources }).map(({ name }) => name),
        ['scan.pdf'],
    );
});

test('a refused file keeps its preview when it can be shown', () => {
    const previews = createBatchSources(
        [
            picked('scan.pdf'),
            picked('signed.pdf', 'digitallySignedPdf'),
            picked('moving.png', 'animatedImage'),
            picked('locked.pdf', 'protectedPdf'),
            picked('huge.pdf', 'sourceTooLarge'),
        ],
        new Set(),
        () => crypto.randomUUID(),
    ).map(hasPreview);

    assert.deepEqual(previews, [true, true, true, false, false]);
});
