import {
    batchWorkspaceReducer,
    DEFAULT_BATCH_SETTINGS,
    INITIAL_BATCH_WORKSPACE,
} from './batch-compression.model';
import { createBatchSources } from './batch-compression.sources';
import type {
    BatchCompressionResult,
    BatchSource,
    BatchWorkspaceState,
} from './batch-compression.types';

export function source(name: string, id = name): BatchSource {
    return createBatchSources(
        [{ name, path: `/source/${name}`, originalBytes: 1_000 }],
        new Set(),
        () => id,
    )[0];
}

export function completedState(sources: BatchSource[]): BatchWorkspaceState {
    const started = batchWorkspaceReducer(
        { ...INITIAL_BATCH_WORKSPACE, sources, destinationPath: '/output' },
        { type: 'runStarted', sourceIds: sources.map((item) => item.id) },
    );
    const result: BatchCompressionResult = {
        files: sources.map((item) => ({
            sourceId: item.id,
            sourcePath: item.path,
            outputPath: `/output/${item.name}`,
            status: 'compressed',
            originalBytes: 1_000,
            outputBytes: 600,
        })),
    };
    return batchWorkspaceReducer(started, {
        type: 'runCompleted',
        result,
        settings: DEFAULT_BATCH_SETTINGS,
    });
}
