import { useCallback } from 'react';
import type { SourceFile } from '@/capabilities/document-sources';
import { type RecordDiagnostic, toDiagnosticMessage, useDiagnostics } from '@/shared/diagnostics';
import { withSourceName } from '@/shared/errors';
import { useTranslation } from '@/shared/i18n';
import type { FileEdits, FinalPage } from '../model/merge.types';
import type { useOptimize } from '../model/optimize.hook';
import { type MergeExportPort, useMergeExportPort } from './merge.port';
import { buildMergeRequest } from './merge-request.mapper';
import type { MergeNotificationsApi } from './notifications.port';

interface ExportActionDeps {
    files: SourceFile[];
    finalPages: FinalPage[];
    editsByFile: Record<string, FileEdits>;
    notifications: MergeNotificationsApi;
    optimize: Pick<
        ReturnType<typeof useOptimize>,
        'imageFit' | 'optimizationPreset' | 'optimizeOptions'
    >;
}

/**
 * Exports the current composition as a single PDF.
 *
 * It:
 * - prompts the user for an output path
 * - records diagnostics metadata for support
 * - shows user-facing progress/toasts
 */
export async function runMergeExport({
    files,
    finalPages,
    editsByFile,
    notifications,
    optimize,
    mergePort,
    record,
    t,
}: ExportActionDeps & {
    mergePort: MergeExportPort;
    record: RecordDiagnostic;
    t: ReturnType<typeof useTranslation>['t'];
}) {
    if (finalPages.length === 0 || notifications.isBusy) return;
    let mergeStarted = false;
    try {
        const outputPath = await mergePort.savePDFDialog(
            t('header.defaultExportFilename'),
            t('dialogs.filters.pdf'),
        );
        if (!outputPath) return;
        if (!notifications.beginMerge()) return;
        mergeStarted = true;
        const req = buildMergeRequest(
            finalPages,
            editsByFile,
            outputPath,
            optimize.imageFit,
            optimize.optimizeOptions,
        );
        record({
            category: 'export',
            severity: 'info',
            message: 'PDF export started',
            metadata: {
                pageCount: finalPages.length,
                optimizationPreset: optimize.optimizationPreset,
                imageFit: optimize.imageFit,
            },
        });
        const result = await mergePort.mergePDFs(req);
        notifications.completeMerge();
        const { optimizationFailedCount, hasSignedSources } = result;
        record(
            optimizationFailedCount > 0
                ? {
                      category: 'export',
                      severity: 'warn',
                      message: 'PDF export completed with optimization warnings',
                      metadata: { optimizationFailedCount, hasSignedSources },
                  }
                : {
                      category: 'export',
                      severity: 'info',
                      message: 'PDF export completed successfully',
                      metadata: { pageCount: finalPages.length, hasSignedSources },
                  },
        );
        notifications.showExportCompleted(result);
    } catch (error) {
        record({
            category: 'export',
            severity: 'error',
            message: `PDF export failed: ${toDiagnosticMessage(error)}`,
        });
        notifications.showError(withSourceName(error, files));
    } finally {
        if (mergeStarted) notifications.finishMerge();
    }
}

/** Returns the callback that runs `runMergeExport` on what the workspace holds. */
export function useExportAction({
    files,
    finalPages,
    editsByFile,
    notifications,
    optimize,
}: ExportActionDeps) {
    const { t } = useTranslation();
    const { record } = useDiagnostics();
    const mergePort = useMergeExportPort();
    const { imageFit, optimizationPreset, optimizeOptions } = optimize;

    return useCallback(
        () =>
            runMergeExport({
                files,
                finalPages,
                editsByFile,
                notifications,
                optimize: { imageFit, optimizationPreset, optimizeOptions },
                mergePort,
                record,
                t,
            }),
        [
            editsByFile,
            files,
            finalPages,
            imageFit,
            mergePort,
            notifications,
            optimizationPreset,
            optimizeOptions,
            record,
            t,
        ],
    );
}
