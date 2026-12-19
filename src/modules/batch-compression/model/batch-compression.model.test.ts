import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import {
    batchWorkspaceReducer,
    DEFAULT_BATCH_SETTINGS,
    INITIAL_BATCH_WORKSPACE,
    runnableSources,
} from './batch-compression.model';
import { currentSummary } from './batch-compression.summary';
import { completedState, source } from './batch-compression.test-support';

describe('batch workspace reducer', () => {
    test('settles files progressively and preserves completed results after a fatal failure', () => {
        const first = source('first.png');
        const second = source('second.png');
        const started = batchWorkspaceReducer(
            {
                ...INITIAL_BATCH_WORKSPACE,
                sources: [first, second],
                destinationPath: '/output',
            },
            { type: 'runStarted', sourceIds: [first.id, second.id] },
        );
        const progressed = batchWorkspaceReducer(started, {
            type: 'runFileCompleted',
            file: {
                sourceId: first.id,
                sourcePath: first.path,
                outputPath: '/output/first.jpg',
                status: 'compressed',
                originalBytes: 1_000,
                outputBytes: 600,
            },
            settings: DEFAULT_BATCH_SETTINGS,
        });

        assert.deepEqual(progressed.runProgress, { completed: 1, total: 2 });
        assert.deepEqual(
            progressed.sources.map((item) => item.state),
            ['compressed', 'running'],
        );
        assert.equal(currentSummary(progressed).compressed, 1);

        const failed = batchWorkspaceReducer(progressed, {
            type: 'runFailed',
            sourceIds: [first.id, second.id],
            settings: DEFAULT_BATCH_SETTINGS,
        });

        assert.equal(failed.runProgress, null);
        assert.deepEqual(
            failed.sources.map((item) => item.state),
            ['compressed', 'failed'],
        );
        assert.deepEqual(failed.sources[1].result, {
            sourceId: second.id,
            sourcePath: second.path,
            status: 'failed',
            failureReason: 'runFailed',
        });
    });

    test('marks only sources affected by a settings change and restores them when reverted', () => {
        const initial = completedState([source('document.pdf'), source('photo.webp')]);
        const changedSettings = {
            ...DEFAULT_BATCH_SETTINGS,
            imageOutputMode: 'keepSourceFormat' as const,
        };

        const changed = batchWorkspaceReducer(initial, {
            type: 'settingsChanged',
            settings: changedSettings,
        });

        assert.deepEqual(
            changed.sources.map((item) => item.state),
            ['compressed', 'needsUpdate'],
        );
        assert.deepEqual(
            runnableSources(changed).map((item) => item.name),
            ['photo.webp'],
        );

        const reverted = batchWorkspaceReducer(changed, {
            type: 'settingsChanged',
            settings: DEFAULT_BATCH_SETTINGS,
        });
        assert.deepEqual(
            reverted.sources.map((item) => item.state),
            ['compressed', 'compressed'],
        );
    });

    test('changing destination invalidates successful outputs but not skipped rows', () => {
        const supported = source('photo.png');
        const unsupported = source('archive.gif');
        let state = completedState([supported]);
        state = {
            ...state,
            sources: [
                ...state.sources,
                {
                    ...unsupported,
                    state: 'skipped',
                    completedFingerprint: 'skip:unsupportedFormat',
                    result: {
                        sourceId: unsupported.id,
                        sourcePath: unsupported.path,
                        status: 'skipped',
                        skipReason: 'unsupportedFormat',
                    },
                },
            ],
        };

        const changed = batchWorkspaceReducer(state, {
            type: 'destinationChanged',
            path: '/other-output',
        });

        assert.deepEqual(
            changed.sources.map((item) => item.state),
            ['needsUpdate', 'skipped'],
        );
    });

    test('choosing the current destination keeps completed outputs valid', () => {
        const state = completedState([source('photo.png')]);

        const unchanged = batchWorkspaceReducer(state, {
            type: 'destinationChanged',
            path: state.destinationPath,
        });

        assert.equal(unchanged, state);
    });

    test('attributes a fatal run failure to the settings used by that attempt', () => {
        const png = source('photo.png');
        const settings = { ...DEFAULT_BATCH_SETTINGS, preset: 'compact' as const };
        const failed = batchWorkspaceReducer(
            {
                ...INITIAL_BATCH_WORKSPACE,
                sources: [{ ...png, state: 'running' }],
                settings,
                destinationPath: '/output',
                isRunning: true,
            },
            {
                type: 'runFailed',
                sourceIds: [png.id],
                settings,
            },
        );

        assert.equal(failed.sources[0].state, 'failed');
        assert.equal(currentSummary(failed).failed, 1);
    });
});
