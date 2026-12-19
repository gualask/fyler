import type { AvailableUpdate } from '@/infrastructure/platform/updater';

export type UpdateCheckStatus = 'checking' | 'up-to-date' | 'available' | 'failed';

export interface AppUpdaterState {
    checkStatus: UpdateCheckStatus;
    update: AvailableUpdate | null;
    installing: boolean;
    progress: number | null;
    dismissed: boolean;
    error: string | null;
}

export type AppUpdaterAction =
    | { type: 'check-started' }
    | { type: 'no-update-found' }
    | { type: 'check-failed' }
    | { type: 'update-found'; update: AvailableUpdate }
    | { type: 'install-started' }
    | { type: 'install-progress'; progress: number | null }
    | { type: 'install-failed'; error: string }
    | { type: 'dismissed' };

/** The app checks as soon as it starts, so there is no state before the first check. */
export const initialAppUpdaterState: AppUpdaterState = {
    checkStatus: 'checking',
    update: null,
    installing: false,
    progress: null,
    dismissed: false,
    error: null,
};

export function appUpdaterReducer(
    state: AppUpdaterState,
    action: AppUpdaterAction,
): AppUpdaterState {
    switch (action.type) {
        case 'check-started':
            return { ...state, checkStatus: 'checking' };
        case 'no-update-found':
            return { ...state, checkStatus: 'up-to-date' };
        case 'check-failed':
            return { ...state, checkStatus: 'failed' };
        case 'update-found':
            // A new check offers again an update the user had put off.
            return {
                ...state,
                checkStatus: 'available',
                update: action.update,
                dismissed: false,
            };
        case 'install-started':
            return {
                ...state,
                installing: true,
                progress: 0,
                error: null,
            };
        case 'install-progress':
            return {
                ...state,
                progress: action.progress,
            };
        case 'install-failed':
            return {
                ...state,
                installing: false,
                progress: null,
                error: action.error,
            };
        case 'dismissed':
            return {
                ...state,
                dismissed: true,
                error: null,
            };
        default:
            return state;
    }
}
