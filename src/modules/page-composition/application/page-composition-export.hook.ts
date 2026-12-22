import { type RefObject, useCallback, useState } from 'react';

import { DEFAULT_JPEG_QUALITY } from '@/capabilities/compression-profiles';
import type { RecordDiagnostic } from '@/shared/diagnostics';
import { toDiagnosticMessage, useDiagnostics } from '@/shared/diagnostics';
import { withSourceName } from '@/shared/errors';
import { useTranslation } from '@/shared/i18n';
import {
    type CompositionCompressionPreset,
    type CompositionJpegQuality,
    type CompositionOutputFormat,
    canExportComposition,
    namedImageFiles,
    type PageComposition,
    toExportRequest,
} from '../model';
import type { PageCompositionNotifications } from './page-composition.port';
import { type PageCompositionPort, usePageCompositionPort } from './page-composition.port';

type ExportSettings = {
    outputFormat: CompositionOutputFormat;
    preset: CompositionCompressionPreset;
    jpegQuality: CompositionJpegQuality;
};

export async function runPageCompositionExport({
    composition,
    settings,
    compositionPort,
    notifications,
    record,
    t,
}: {
    composition: PageComposition;
    settings: ExportSettings;
    compositionPort: PageCompositionPort;
    notifications: PageCompositionNotifications;
    record: RecordDiagnostic;
    t: ReturnType<typeof useTranslation>['t'];
}) {
    if (!canExportComposition(composition)) return;
    let exportStarted = false;
    try {
        const isPdf = settings.outputFormat === 'pdf';
        const outputPath = await compositionPort.selectOutput(
            t(isPdf ? 'pageComposition.defaultFilenamePdf' : 'pageComposition.defaultFilenameJpeg'),
            t(isPdf ? 'dialogs.filters.pdf' : 'dialogs.filters.jpeg'),
            isPdf ? 'pdf' : 'jpg',
        );
        if (!outputPath || !notifications.beginPageComposition()) return;
        exportStarted = true;
        record({
            category: 'export',
            severity: 'info',
            message: 'Page composition export started',
            metadata: {
                outputFormat: settings.outputFormat,
                preset: settings.preset,
                jpegQuality: settings.jpegQuality,
                layout: composition.layout,
            },
        });
        await compositionPort.exportComposition(
            toExportRequest(
                composition,
                outputPath,
                settings.outputFormat,
                settings.preset,
                settings.jpegQuality,
            ),
        );
        notifications.completePageComposition();
        record({
            category: 'export',
            severity: 'info',
            message: 'Page composition export completed',
        });
        notifications.showExportCompleted();
    } catch (error) {
        record({
            category: 'export',
            severity: 'error',
            message: `Page composition export failed: ${toDiagnosticMessage(error)}`,
        });
        notifications.showError(withSourceName(error, namedImageFiles(composition)));
    } finally {
        if (exportStarted) notifications.finishPageComposition();
    }
}

/** The most careful preset: the names and numbers on a document must stay readable in print. */
const DEFAULT_COMPOSITION_PRESET: CompositionCompressionPreset = 'light';

export function usePageCompositionExport(
    compositionRef: RefObject<PageComposition>,
    notifications: PageCompositionNotifications,
) {
    const { t } = useTranslation();
    const { record } = useDiagnostics();
    const compositionPort = usePageCompositionPort();
    const [preset, setPreset] = useState(DEFAULT_COMPOSITION_PRESET);
    const [jpegQuality, setJpegQuality] = useState<CompositionJpegQuality>(DEFAULT_JPEG_QUALITY);
    const [outputFormat, setOutputFormat] = useState<CompositionOutputFormat>('pdf');

    const exportComposition = useCallback(
        () =>
            runPageCompositionExport({
                composition: compositionRef.current,
                settings: { outputFormat, preset, jpegQuality },
                compositionPort,
                notifications,
                record,
                t,
            }),
        [
            compositionPort,
            compositionRef,
            jpegQuality,
            notifications,
            outputFormat,
            preset,
            record,
            t,
        ],
    );

    return {
        outputFormat,
        setOutputFormat,
        preset,
        setPreset,
        jpegQuality,
        setJpegQuality,
        exportComposition,
    };
}
