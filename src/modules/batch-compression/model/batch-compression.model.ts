import { DEFAULT_JPEG_QUALITY } from '@/capabilities/compression-profiles';
import { completedFingerprint, settingsFingerprint } from './batch-compression.fingerprint';
import type {
    BatchCompressionResult,
    BatchCompressionSettings,
    BatchFileResult,
    BatchSource,
    BatchWorkspaceState,
} from './batch-compression.types';

export const DEFAULT_BATCH_SETTINGS: BatchCompressionSettings = {
    // Whoever compresses files wants them clearly smaller, so this starts from a stronger preset
    // than the workflows that make a new document.
    preset: 'balanced',
    imageOutputMode: 'convertToJpeg',
    // Always sent, the default too: see `explicitJpegQuality` for the workflows that leave it out.
    jpegQuality: DEFAULT_JPEG_QUALITY,
    jpegBackground: [255, 255, 255],
};

export const INITIAL_BATCH_WORKSPACE: BatchWorkspaceState = {
    sources: [],
    settings: DEFAULT_BATCH_SETTINGS,
    destinationPath: '',
    isRunning: false,
    runProgress: null,
};

export type BatchWorkspaceAction =
    | { type: 'sourcesAdded'; sources: BatchSource[] }
    | { type: 'sourceRemoved'; sourceId: string }
    | { type: 'sourcesCleared' }
    | { type: 'settingsChanged'; settings: BatchCompressionSettings }
    | { type: 'destinationChanged'; path: string }
    | { type: 'runStarted'; sourceIds: string[] }
    | {
          type: 'runFileCompleted';
          file: BatchFileResult;
          settings: BatchCompressionSettings;
      }
    | {
          type: 'runCompleted';
          result: BatchCompressionResult;
          settings: BatchCompressionSettings;
      }
    | {
          type: 'runFailed';
          sourceIds: string[];
          settings: BatchCompressionSettings;
      };

function stateFromResult(result: BatchFileResult): BatchSource['state'] {
    return result.status;
}

function sourcesForSettings(
    sources: BatchSource[],
    settings: BatchCompressionSettings,
): BatchSource[] {
    return sources.map((source) => {
        if (!source.completedFingerprint || source.state === 'failed') return source;
        const current = settingsFingerprint(source, settings);
        return current === source.completedFingerprint
            ? { ...source, state: source.result ? stateFromResult(source.result) : source.state }
            : { ...source, state: 'needsUpdate' };
    });
}

function sourcesForDestination(sources: BatchSource[]): BatchSource[] {
    return sources.map((source) =>
        source.result && ['compressed', 'alreadyOptimized'].includes(source.result.status)
            ? { ...source, state: 'needsUpdate' }
            : source,
    );
}

function startedSources(sources: BatchSource[], sourceIds: string[]): BatchSource[] {
    const running = new Set(sourceIds);
    return sources.map((source) =>
        running.has(source.id) ? { ...source, state: 'running' } : source,
    );
}

function completedSources(
    sources: BatchSource[],
    result: BatchCompressionResult,
    settings: BatchCompressionSettings,
): BatchSource[] {
    const results = new Map(result.files.map((file) => [file.sourceId, file]));
    return sources.map((source) => {
        const file = results.get(source.id);
        if (!file) return source;
        return {
            ...source,
            state: stateFromResult(file),
            result: file,
            completedFingerprint: completedFingerprint(source, file, settings),
        };
    });
}

function completedSource(
    sources: BatchSource[],
    file: BatchFileResult,
    settings: BatchCompressionSettings,
): BatchSource[] {
    return sources.map((source) => {
        if (source.id !== file.sourceId || source.state !== 'running') return source;
        return {
            ...source,
            state: stateFromResult(file),
            result: file,
            completedFingerprint: completedFingerprint(source, file, settings),
        };
    });
}

function failedSources(
    sources: BatchSource[],
    sourceIds: string[],
    settings: BatchCompressionSettings,
): BatchSource[] {
    const failed = new Set(sourceIds);
    return sources.map((source) =>
        failed.has(source.id) && source.state === 'running'
            ? {
                  ...source,
                  state: 'failed',
                  result: {
                      sourceId: source.id,
                      sourcePath: source.path,
                      status: 'failed',
                      failureReason: 'runFailed',
                  },
                  completedFingerprint: settingsFingerprint(
                      { ...source, result: undefined },
                      settings,
                  ),
              }
            : source,
    );
}

export function batchWorkspaceReducer(
    state: BatchWorkspaceState,
    action: BatchWorkspaceAction,
): BatchWorkspaceState {
    switch (action.type) {
        case 'sourcesAdded':
            return { ...state, sources: [...state.sources, ...action.sources] };
        case 'sourceRemoved':
            return {
                ...state,
                sources: state.sources.filter((source) => source.id !== action.sourceId),
            };
        case 'sourcesCleared':
            return { ...state, sources: [] };
        case 'settingsChanged':
            return {
                ...state,
                settings: action.settings,
                sources: sourcesForSettings(state.sources, action.settings),
            };
        case 'destinationChanged':
            if (action.path === state.destinationPath) return state;
            return {
                ...state,
                destinationPath: action.path,
                sources: sourcesForDestination(state.sources),
            };
        case 'runStarted':
            return {
                ...state,
                isRunning: true,
                runProgress: { completed: 0, total: action.sourceIds.length },
                sources: startedSources(state.sources, action.sourceIds),
            };
        case 'runFileCompleted': {
            const wasRunning = state.sources.some(
                (source) => source.id === action.file.sourceId && source.state === 'running',
            );
            return {
                ...state,
                runProgress:
                    wasRunning && state.runProgress
                        ? {
                              ...state.runProgress,
                              completed: Math.min(
                                  state.runProgress.completed + 1,
                                  state.runProgress.total,
                              ),
                          }
                        : state.runProgress,
                sources: completedSource(state.sources, action.file, action.settings),
            };
        }
        case 'runCompleted':
            return {
                ...state,
                isRunning: false,
                runProgress: null,
                sources: completedSources(state.sources, action.result, action.settings),
            };
        case 'runFailed':
            return {
                ...state,
                isRunning: false,
                runProgress: null,
                sources: failedSources(state.sources, action.sourceIds, action.settings),
            };
    }
}

/**
 * Whether dropping the list would lose something the user still has to do. A file that failed does
 * not count: it was tried, and its result was shown.
 */
export function hasFilesToCompress(state: BatchWorkspaceState): boolean {
    return state.sources.some((source) => ['ready', 'needsUpdate'].includes(source.state));
}

export function runnableSources(state: BatchWorkspaceState): BatchSource[] {
    return state.sources.filter((source) =>
        ['ready', 'failed', 'needsUpdate'].includes(source.state),
    );
}
