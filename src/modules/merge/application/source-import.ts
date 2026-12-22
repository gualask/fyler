import type { OpenFilesResult, SkippedFile, SourceFile } from '@/capabilities/document-sources';
import type { RecordDiagnostic } from '@/shared/diagnostics';
import { toDiagnosticMessage } from '@/shared/diagnostics';
import { classifyAddFilesResult } from './add-files-action-result';
import type { MergeNotificationsApi } from './notifications.port';

/** Where files come from, in the words a support report uses. */
type SourceImportOrigin = { startedMessage: string; emptyMessage: string };

export const PICKED_FILES: SourceImportOrigin = {
    startedMessage: 'Open files dialog started',
    emptyMessage: 'Open files dialog canceled',
};

export const DROPPED_FILES: SourceImportOrigin = {
    startedMessage: 'Dropped files import started',
    emptyMessage: 'Dropped files added nothing new',
};

export type AddFiles = (
    openFiles: () => Promise<OpenFilesResult>,
    options: { onImportReady: () => void },
) => Promise<{ files: SourceFile[]; skippedErrors: SkippedFile[] }>;

type SourceImportRequest = {
    origin: SourceImportOrigin;
    openFiles: () => Promise<OpenFilesResult>;
    addFiles: AddFiles;
    notifications: Pick<
        MergeNotificationsApi,
        'beginOpeningFiles' | 'finishOpeningFiles' | 'showError'
    >;
    record: RecordDiagnostic;
};

/** The one way files enter the workspace, picked or dropped, so both leave the same trace. */
export async function importSources({
    origin,
    openFiles,
    addFiles,
    notifications,
    record,
}: SourceImportRequest) {
    if (!notifications.beginOpeningFiles()) return;
    record({ category: 'files', severity: 'info', message: origin.startedMessage });
    try {
        const { files, skippedErrors } = await addFiles(openFiles, {
            onImportReady: notifications.finishOpeningFiles,
        });
        const result = classifyAddFilesResult({
            addedCount: files.length,
            skippedCount: skippedErrors.length,
            emptyMessage: origin.emptyMessage,
        });
        record({
            category: 'files',
            severity: result.diagnosticSeverity,
            message: result.diagnosticMessage,
            metadata: result.metadata,
        });
    } catch (error) {
        record({
            category: 'files',
            severity: 'error',
            message: `Open files failed: ${toDiagnosticMessage(error)}`,
        });
        notifications.showError(error);
    } finally {
        notifications.finishOpeningFiles();
    }
}
