import type { Dispatch } from 'react';

import type { AvailableUpdate } from '@/infrastructure/platform/updater';
import type { RecordDiagnostic } from '@/shared/diagnostics';
import { getErrorMessage } from '@/shared/errors';
import type { AppUpdaterAction } from './app-updater.reducer';

interface UpdateCheckOptions {
    loadUpdater: () => Promise<{ checkForUpdate: () => Promise<AvailableUpdate | null> }>;
    dispatch: Dispatch<AppUpdaterAction>;
    record: RecordDiagnostic;
}

/** Runs one update check and reports every outcome, a failed check included. */
export async function runUpdateCheck({ loadUpdater, dispatch, record }: UpdateCheckOptions) {
    dispatch({ type: 'check-started' });

    try {
        const { checkForUpdate } = await loadUpdater();
        const update = await checkForUpdate();
        dispatch(update ? { type: 'update-found', update } : { type: 'no-update-found' });
    } catch (error) {
        record({
            category: 'update',
            severity: 'warn',
            message: `Update check failed: ${getErrorMessage(error)}`,
        });
        dispatch({ type: 'check-failed' });
    }
}
