import { type Dispatch, type RefObject, type SetStateAction, useCallback, useState } from 'react';

import type { OpenFilesResult, SourceFile } from '@/capabilities/document-sources';
import {
    type DocumentSourcesPort,
    useDocumentSourcesPort,
} from '@/capabilities/document-sources/source.port';
import { usePdfCache } from '@/infrastructure/pdfjs';
import { toDiagnosticMessage, useDiagnostics } from '@/shared/diagnostics';
import { useTranslation } from '@/shared/i18n';
import {
    type CompositionRegionKey,
    type CompositionSource,
    ownedSourceIds,
    type PageComposition,
    type PageCompositionAction,
} from '../model';
import { useCompositionFileDrop } from './composition-file-drop.hook';
import { useCompositionPasswordPrompt } from './composition-password-prompt.hook';
import {
    type PageCompositionNotifications,
    type PageCompositionPort,
    usePageCompositionPort,
} from './page-composition.port';
import type { DiagnosticEvent, RecordDiagnostic } from './page-composition-diagnostics';
import { limitCompositionDropPaths } from './page-composition-drop-policy';
import { rasterizePdfPage } from './pdf-page-raster';

type PickerState = {
    region: CompositionRegionKey;
    file: SourceFile;
    newlyImported: boolean;
};

type AcquisitionContext = {
    notifications: PageCompositionNotifications;
    compositionRef: RefObject<PageComposition>;
    documentSources: DocumentSourcesPort;
    compositionPort: PageCompositionPort;
    pdfCache: ReturnType<typeof usePdfCache>;
    commit: (action: PageCompositionAction) => void;
    releaseFiles: (files: SourceFile[]) => void;
    focusRegion: (region: CompositionRegionKey) => void;
    setStatus: Dispatch<SetStateAction<string>>;
    record: RecordDiagnostic;
};

function sourceAddedEvent(
    region: CompositionRegionKey,
    kind: CompositionSource['kind'],
): DiagnosticEvent {
    return {
        category: 'files',
        severity: 'info',
        message: 'Page composition source added',
        metadata: { region, kind },
    };
}

function resolveImportResult(result: OpenFilesResult) {
    const file = result.files[0];
    if (file) {
        return {
            candidate: { kind: 'source' as const, file },
            unusedFiles: result.files.slice(1),
            unusedProtectedPaths: result.passwordRequired.map((item) => item.originalPath),
        };
    }
    const protectedFile = result.passwordRequired[0];
    if (protectedFile) {
        return {
            candidate: { kind: 'password' as const, file: protectedFile },
            unusedFiles: [],
            unusedProtectedPaths: result.passwordRequired.slice(1).map((item) => item.originalPath),
        };
    }
    return {
        candidate: { kind: 'empty' as const },
        unusedFiles: [],
        unusedProtectedPaths: [],
    };
}

type ImportContext = Pick<
    AcquisitionContext,
    'notifications' | 'documentSources' | 'commit' | 'releaseFiles' | 'focusRegion' | 'record'
>;
type ImportResolution = Pick<
    ReturnType<typeof usePdfSourceResolution>,
    'requestPage' | 'requestPassword'
>;

async function applyImportResult(
    context: ImportContext,
    pdfResolution: ImportResolution,
    region: CompositionRegionKey,
    result: OpenFilesResult,
) {
    const resolution = resolveImportResult(result);
    context.releaseFiles(resolution.unusedFiles);
    if (resolution.unusedProtectedPaths.length > 0) {
        await context.documentSources.discardPendingSources(resolution.unusedProtectedPaths);
    }
    if (resolution.candidate.kind === 'password') {
        pdfResolution.requestPassword({ region, file: resolution.candidate.file });
        return;
    }
    if (resolution.candidate.kind === 'empty') {
        context.focusRegion(region);
        return;
    }
    const { file } = resolution.candidate;
    if (file.kind !== 'image') {
        pdfResolution.requestPage({ region, file, newlyImported: true });
        return;
    }
    context.commit({ type: 'assign', region, source: { kind: 'image', file } });
    context.record(sourceAddedEvent(region, 'image'));
    context.focusRegion(region);
}

function usePdfSourceResolution(
    context: AcquisitionContext,
    messages: { rasterizing: string; ready: string; error: string },
) {
    const {
        compositionRef,
        documentSources,
        compositionPort,
        pdfCache,
        commit,
        releaseFiles,
        focusRegion,
        notifications,
        setStatus,
        record,
    } = context;
    const [picker, setPicker] = useState<PickerState | null>(null);
    const requestUnlockedPage = useCallback(
        (region: CompositionRegionKey, file: SourceFile) =>
            setPicker({ region, file, newlyImported: true }),
        [],
    );
    const { requestPassword, passwordDialog } = useCompositionPasswordPrompt({
        documentSources,
        setPdfPassword: pdfCache.setPdfPassword,
        focusRegion,
        record,
        onUnlocked: requestUnlockedPage,
    });
    const cancelPicker = useCallback(() => {
        if (!picker) return;
        if (
            picker.newlyImported &&
            !ownedSourceIds(compositionRef.current).includes(picker.file.id)
        ) {
            releaseFiles([picker.file]);
        }
        const region = picker.region;
        setPicker(null);
        focusRegion(region);
    }, [compositionRef, focusRegion, picker, releaseFiles]);
    const confirmPdfPage = useCallback(
        async (pageNum: number) => {
            if (!picker) return;
            try {
                setStatus(messages.rasterizing);
                const document = await pdfCache.getPdfDocument(picker.file);
                const bytes = await rasterizePdfPage(document, pageNum);
                const rasterFile = await compositionPort.registerPdfPageRaster(bytes);
                commit({
                    type: 'assign',
                    region: picker.region,
                    source: { kind: 'pdf-page', file: picker.file, pageNum, rasterFile },
                });
                record(sourceAddedEvent(picker.region, 'pdf-page'));
                const region = picker.region;
                setPicker(null);
                setStatus(messages.ready);
                focusRegion(region);
            } catch (error) {
                record({
                    category: 'files',
                    severity: 'error',
                    message: `Page composition PDF page preparation failed: ${toDiagnosticMessage(error)}`,
                });
                notifications.showError(error);
                setStatus(messages.error);
                throw error;
            }
        },
        [
            commit,
            compositionPort,
            focusRegion,
            messages,
            notifications,
            pdfCache,
            picker,
            record,
            setStatus,
        ],
    );
    return {
        picker,
        passwordDialog,
        requestPage: setPicker,
        requestPassword,
        cancelPicker,
        confirmPdfPage,
    };
}

/** Opens files for a region and gives it the first usable one. */
export async function importIntoRegion(
    context: ImportContext,
    pdfResolution: ImportResolution,
    region: CompositionRegionKey,
    openFiles: () => Promise<OpenFilesResult>,
) {
    const { notifications, focusRegion, record } = context;
    if (!notifications.beginOpeningFiles()) return;
    try {
        await applyImportResult(context, pdfResolution, region, await openFiles());
    } catch (error) {
        record({
            category: 'files',
            severity: 'error',
            message: `Page composition source import failed: ${toDiagnosticMessage(error)}`,
        });
        notifications.showError(error);
        focusRegion(region);
    } finally {
        notifications.finishOpeningFiles();
    }
}

function useSourceImport(
    context: AcquisitionContext,
    pdfResolution: ReturnType<typeof usePdfSourceResolution>,
    filterLabel: string,
) {
    const { documentSources } = context;
    const chooseSource = useCallback(
        (region: CompositionRegionKey) =>
            importIntoRegion(context, pdfResolution, region, () =>
                documentSources.openFilesDialog(filterLabel),
            ),
        [context, documentSources, filterLabel, pdfResolution],
    );
    const importDroppedFiles = useCallback(
        (region: CompositionRegionKey, paths: string[]) =>
            importIntoRegion(context, pdfResolution, region, () =>
                documentSources.openFilesFromPaths(limitCompositionDropPaths(paths)),
            ),
        [context, documentSources, pdfResolution],
    );
    return { chooseSource, importDroppedFiles };
}

export function usePageCompositionSourceAcquisition({
    notifications,
    compositionRef,
    regionRefs,
    commit,
    releaseFiles,
    focusRegion,
    setStatus,
    dropDisabled,
}: {
    notifications: PageCompositionNotifications;
    compositionRef: RefObject<PageComposition>;
    regionRefs: Record<CompositionRegionKey, RefObject<HTMLElement | null>>;
    commit: (action: PageCompositionAction) => void;
    releaseFiles: (files: SourceFile[]) => void;
    focusRegion: (region: CompositionRegionKey) => void;
    setStatus: Dispatch<SetStateAction<string>>;
    dropDisabled: boolean;
}) {
    const { t } = useTranslation();
    const { record } = useDiagnostics();
    const documentSources = useDocumentSourcesPort();
    const compositionPort = usePageCompositionPort();
    const pdfCache = usePdfCache();
    const context = {
        notifications,
        compositionRef,
        documentSources,
        compositionPort,
        pdfCache,
        commit,
        releaseFiles,
        focusRegion,
        setStatus,
        record,
    };
    const pdfResolution = usePdfSourceResolution(context, {
        rasterizing: t('pageComposition.rasterizing'),
        ready: t('pageComposition.sourceReady'),
        error: t('pageComposition.rasterError'),
    });
    const sourceImport = useSourceImport(
        context,
        pdfResolution,
        t('dialogs.filters.documentsAndImages'),
    );
    const dragRegion = useCompositionFileDrop({
        enabled:
            !notifications.isBusy &&
            !pdfResolution.picker &&
            !pdfResolution.passwordDialog.open &&
            !dropDisabled,
        listen: documentSources.listenForFileDrag,
        regionRefs,
        onDrop: (region, paths) => void sourceImport.importDroppedFiles(region, paths),
    });

    return {
        picker: pdfResolution.picker,
        passwordDialog: pdfResolution.passwordDialog,
        dragRegion,
        chooseSource: sourceImport.chooseSource,
        cancelPicker: pdfResolution.cancelPicker,
        confirmPdfPage: pdfResolution.confirmPdfPage,
    };
}
