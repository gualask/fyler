import { useCallback } from 'react';
import { useDiagnostics } from '@/shared/diagnostics';
import type { MergeNotificationsApi } from './notifications.port';
import { DROPPED_FILES, importSources, PICKED_FILES } from './source-import';
import type { useWorkspace } from './workspace';

interface AddFilesActionDeps {
    workspace: ReturnType<typeof useWorkspace>;
    notifications: MergeNotificationsApi;
}

export function useAddFilesAction({ workspace, notifications }: AddFilesActionDeps) {
    const { record } = useDiagnostics();
    const { addFiles, openSourceFiles, openDroppedFiles } = workspace;

    const addPickedFiles = useCallback(() => {
        void importSources({
            origin: PICKED_FILES,
            openFiles: openSourceFiles,
            addFiles,
            notifications,
            record,
        });
    }, [addFiles, notifications, openSourceFiles, record]);

    const addDroppedFiles = useCallback(
        (paths: string[]) => {
            void importSources({
                origin: DROPPED_FILES,
                openFiles: () => openDroppedFiles(paths),
                addFiles,
                notifications,
                record,
            });
        },
        [addFiles, notifications, openDroppedFiles, record],
    );

    return { addPickedFiles, addDroppedFiles };
}
