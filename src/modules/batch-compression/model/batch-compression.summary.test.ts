import assert from 'node:assert/strict';
import { test } from 'vitest';

import {
    batchWorkspaceReducer,
    DEFAULT_BATCH_SETTINGS,
    INITIAL_BATCH_WORKSPACE,
} from './batch-compression.model';
import { currentSummary } from './batch-compression.summary';
import { completedState, source } from './batch-compression.test-support';
import type { BatchSource } from './batch-compression.types';

function refused(name: string): BatchSource {
    return { ...source(name), refusal: 'protectedPdf', state: 'skipped' };
}

test('excludes stale results from current aggregate totals', () => {
    const initial = completedState([source('document.pdf'), source('photo.png')]);
    const changed = batchWorkspaceReducer(initial, {
        type: 'settingsChanged',
        settings: { ...DEFAULT_BATCH_SETTINGS, preset: 'compact' },
    });

    assert.deepEqual(currentSummary(changed), {
        compressed: 0,
        alreadyOptimized: 0,
        skipped: 0,
        failed: 0,
        originalBytes: 0,
        outputBytes: 0,
    });
});

test('counts in the size totals only the files a run wrote', () => {
    const written = source('photo.png');
    const locked = source('locked.pdf');
    const started = batchWorkspaceReducer(
        { ...INITIAL_BATCH_WORKSPACE, sources: [written, locked], destinationPath: '/output' },
        { type: 'runStarted', sourceIds: [written.id, locked.id] },
    );

    const completed = batchWorkspaceReducer(started, {
        type: 'runCompleted',
        result: {
            files: [
                {
                    sourceId: written.id,
                    sourcePath: written.path,
                    outputPath: '/output/photo.jpg',
                    status: 'compressed',
                    originalBytes: 1_000,
                    outputBytes: 600,
                },
                {
                    sourceId: locked.id,
                    sourcePath: locked.path,
                    status: 'skipped',
                    skipReason: 'protectedPdf',
                    originalBytes: 5_000,
                },
            ],
        },
        settings: DEFAULT_BATCH_SETTINGS,
    });

    assert.deepEqual(currentSummary(completed), {
        compressed: 1,
        alreadyOptimized: 0,
        skipped: 1,
        failed: 0,
        originalBytes: 1_000,
        outputBytes: 600,
    });
});

test('a refused file counts as skipped once there is a run to count it with', () => {
    const waiting = { ...INITIAL_BATCH_WORKSPACE, sources: [refused('locked.pdf')] };
    const done = completedState([source('photo.png')]);
    const withRefused = { ...done, sources: [...done.sources, refused('locked.pdf')] };

    assert.equal(currentSummary(waiting).skipped, 0);
    assert.equal(currentSummary({ ...waiting, isRunning: true }).skipped, 1);
    assert.deepEqual(
        [currentSummary(withRefused).compressed, currentSummary(withRefused).skipped],
        [1, 1],
    );
});
