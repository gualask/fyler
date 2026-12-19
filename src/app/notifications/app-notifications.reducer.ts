import type {
    MergeOperationProgressPayload,
    PageCompositionOperationProgressPayload,
} from '@/shared/contracts/operation-progress';

import type { AppStatusPayload } from './app-events.types';

export type StatusState =
    | { kind: 'error'; message: string }
    | { kind: 'toast'; tone: 'success' | 'warning'; message: string }
    | { kind: 'export-completed' }
    | { kind: 'export-completed-with-optimization-warning'; count: number }
    | { kind: 'import-warning'; payload: AppStatusPayload };

export type LoadingState =
    | { kind: 'opening-files'; completed?: number; total?: number }
    | {
          kind: 'operation-progress';
          operation: 'merge' | 'page-composition';
          phase:
              | MergeOperationProgressPayload['phase']
              | PageCompositionOperationProgressPayload['phase'];
          percentage: number;
      };

export type OperationProgressState = Extract<LoadingState, { kind: 'operation-progress' }>;

export interface AppNotificationsState {
    status: StatusState | null;
    loading: LoadingState | null;
    /** The last operation that completed, on the full bar its progress window closes with. */
    completedOperation: OperationProgressState | null;
}

export type AppNotificationsAction =
    | { type: 'clear-status' }
    | { type: 'show-error'; message: string }
    | { type: 'show-import-warning'; payload: AppStatusPayload }
    | { type: 'show-import-progress'; completed: number; total: number }
    | { type: 'show-opening-files' }
    | { type: 'finish-opening-files' }
    | { type: 'show-operation-preparing'; operation: 'merge' | 'page-composition' }
    | {
          type: 'show-operation-progress';
          payload: MergeOperationProgressPayload | PageCompositionOperationProgressPayload;
      }
    | { type: 'finish-operation'; operation: 'merge' | 'page-composition'; completed: boolean }
    | { type: 'show-export-completed' }
    | { type: 'show-export-completed-with-optimization-warning'; count: number }
    | { type: 'show-toast'; tone: 'success' | 'warning'; message: string };

export const initialAppNotificationsState: AppNotificationsState = {
    status: null,
    loading: null,
    completedOperation: null,
};

function statusForAction(action: AppNotificationsAction): StatusState | null | undefined {
    switch (action.type) {
        case 'clear-status':
            return null;
        case 'show-error':
            return { kind: 'error', message: action.message };
        case 'show-import-warning':
            return { kind: 'import-warning', payload: action.payload };
        case 'show-export-completed':
            return { kind: 'export-completed' };
        case 'show-export-completed-with-optimization-warning':
            return {
                kind: 'export-completed-with-optimization-warning',
                count: action.count,
            };
        case 'show-toast':
            return { kind: 'toast', tone: action.tone, message: action.message };
        default:
            return undefined;
    }
}

function normalizedImportProgress(
    loading: Extract<LoadingState, { kind: 'opening-files' }>,
    completed: number,
    total: number,
): Extract<LoadingState, { kind: 'opening-files' }> {
    const normalizedTotal = Math.max(0, Math.floor(total));
    const normalizedCompleted = Math.min(normalizedTotal, Math.max(0, Math.floor(completed)));
    const nextCompleted =
        loading.total === normalizedTotal
            ? Math.max(loading.completed ?? 0, normalizedCompleted)
            : normalizedCompleted;

    return {
        kind: 'opening-files',
        completed: nextCompleted,
        total: normalizedTotal,
    };
}

export function appNotificationsReducer(
    state: AppNotificationsState,
    action: AppNotificationsAction,
): AppNotificationsState {
    if (action.type === 'show-opening-files') {
        return state.loading === null
            ? { ...state, loading: { kind: 'opening-files' }, completedOperation: null }
            : state;
    }

    if (action.type === 'show-import-progress') {
        if (state.loading?.kind !== 'opening-files') return state;
        return {
            ...state,
            loading: normalizedImportProgress(state.loading, action.completed, action.total),
        };
    }

    if (action.type === 'finish-opening-files') {
        return state.loading?.kind === 'opening-files' ? { ...state, loading: null } : state;
    }

    if (action.type === 'show-operation-preparing') {
        if (state.loading !== null) return state;
        return {
            ...state,
            loading: {
                kind: 'operation-progress',
                operation: action.operation,
                phase: action.operation === 'merge' ? 'preparing-documents' : 'validating',
                percentage: 0,
            },
            completedOperation: null,
        };
    }

    if (action.type === 'show-operation-progress') {
        if (
            state.loading?.kind !== 'operation-progress' ||
            state.loading.operation !== action.payload.operation
        )
            return state;
        return {
            ...state,
            loading: {
                kind: 'operation-progress',
                operation: action.payload.operation,
                phase: action.payload.phase,
                percentage: action.payload.percentage,
            },
        };
    }

    if (action.type === 'finish-operation') {
        if (
            state.loading?.kind !== 'operation-progress' ||
            state.loading.operation !== action.operation
        )
            return state;
        return {
            ...state,
            loading: null,
            completedOperation: action.completed
                ? { ...state.loading, phase: 'saving', percentage: 100 }
                : null,
        };
    }

    const status = statusForAction(action);
    if (status !== undefined) return { ...state, status };

    return state;
}
