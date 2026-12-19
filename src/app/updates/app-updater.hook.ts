import { type Dispatch, useCallback, useEffect, useReducer } from 'react';

import { openLatestRelease } from '@/infrastructure/platform/latest-release';
import type { AvailableUpdate } from '@/infrastructure/platform/updater';
import { type RecordDiagnostic, useDiagnostics } from '@/shared/diagnostics';
import { getErrorMessage } from '@/shared/errors';
import { runUpdateCheck } from './app-updater.check';
import {
    type AppUpdaterAction,
    appUpdaterReducer,
    initialAppUpdaterState,
    type UpdateCheckStatus,
} from './app-updater.reducer';

/** The standalone build has no updater: there the module is neither bundled nor loaded. */
const loadUpdater =
    import.meta.env.MODE === 'standalone'
        ? null
        : () => import('@/infrastructure/platform/updater');

/** How this build gets a new version: it checks by itself, or it sends the user to download it. */
export type UpdateControl =
    | {
          kind: 'check';
          status: UpdateCheckStatus;
          availableVersion: string | null;
          onCheck: () => void;
      }
    | { kind: 'download'; onDownload: () => void };

async function installUpdate(
    update: AvailableUpdate,
    loadRelauncher: () => Promise<{ relaunchApp: () => Promise<void> }>,
    dispatch: Dispatch<AppUpdaterAction>,
    record: RecordDiagnostic,
) {
    dispatch({ type: 'install-started' });

    try {
        const { relaunchApp } = await loadRelauncher();
        await update.downloadAndInstall((pct) => {
            dispatch({ type: 'install-progress', progress: pct });
        });

        await relaunchApp();
    } catch (error) {
        record({
            category: 'update',
            severity: 'error',
            message: `Updater install failed: ${getErrorMessage(error)}`,
        });
        dispatch({ type: 'install-failed', error: getErrorMessage(error) });
    }
}

async function openLatestReleasePage(record: RecordDiagnostic, onError: (error: unknown) => void) {
    try {
        await openLatestRelease();
        record({ category: 'update', severity: 'info', message: 'Opened latest release page' });
    } catch (error) {
        record({
            category: 'update',
            severity: 'error',
            message: `Open latest release failed: ${getErrorMessage(error)}`,
        });
        onError(error);
    }
}

export type AppUpdaterApi = ReturnType<typeof useAppUpdater>;

export function useAppUpdater(onError: (error: unknown) => void) {
    const { record } = useDiagnostics();
    const [state, dispatch] = useReducer(appUpdaterReducer, initialAppUpdaterState);
    const { checkStatus, update } = state;
    const updateVersion = update?.version ?? null;

    const checkForUpdate = useCallback(() => {
        if (loadUpdater) void runUpdateCheck({ loadUpdater, dispatch, record });
    }, [record]);

    useEffect(() => {
        checkForUpdate();
    }, [checkForUpdate]);

    const downloadLatestRelease = useCallback(() => {
        void openLatestReleasePage(record, onError);
    }, [onError, record]);

    const downloadAndInstall = useCallback(async () => {
        if (update && loadUpdater) await installUpdate(update, loadUpdater, dispatch, record);
    }, [record, update]);

    const dismiss = useCallback(() => {
        dispatch({ type: 'dismissed' });
    }, []);

    const control: UpdateControl = loadUpdater
        ? {
              kind: 'check',
              status: checkStatus,
              availableVersion: updateVersion,
              onCheck: checkForUpdate,
          }
        : { kind: 'download', onDownload: downloadLatestRelease };

    return {
        control,
        isDialogOpen: checkStatus === 'available' && !state.dismissed,
        updateVersion,
        installing: state.installing,
        progress: state.progress,
        error: state.error,
        downloadAndInstall,
        dismiss,
    };
}
