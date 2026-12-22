import { type Dispatch, type RefObject, type SetStateAction, useCallback, useState } from 'react';

import type { OpenFilesResult, SourceFile } from '@/capabilities/document-sources';
import {
    type DocumentSourcesPort,
    useDocumentSourcesPort,
} from '@/capabilities/document-sources/source.port';
import { usePdfCache } from '@/infrastructure/pdfjs';
import type { DiagnosticEvent, RecordDiagnostic } from '@/shared/diagnostics';
import { toDiagnosticMessage, useDiagnostics } from '@/shared/diagnostics';
import { useTranslation } from '@/shared/i18n';
import {
    type CompositionRegionKey,
    type CompositionSource,
    ownedFiles,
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
import { rasterizePdfPage } from './pdf-page-raster';

type PickerState = {
    region: CompositionRegionKey;
    file: SourceFile;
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

type ImportContext = Pick<
    AcquisitionContext,
    'notifications' | 'compositionRef' | 'documentSources' | 'commit' | 'focusRegion' | 'record'
>;
type ImportResolution = Pick<
    ReturnType<typeof usePdfSourceResolution>,
    'requestPage' | 'requestPassword'
>;

/**
 * Gives a region the one file it asked for. A file that is already on a side is used again as it
 * is, so a protected PDF does not ask for its password twice.
 */
function applyImportResult(
    context: ImportContext,
    pdfResolution: ImportResolution,
    region: CompositionRegionKey,
    result: OpenFilesResult,
) {
    const [protectedFile] = result.passwordRequired;
    if (protectedFile) {
        pdfResolution.requestPassword({ region, file: protectedFile });
        return;
    }
    const file =
        result.files[0] ??
        ownedFiles(context.compositionRef.current).find(({ id }) =>
            result.alreadyOpen.includes(id),
        );
    if (!file) {
        context.focusRegion(region);
        return;
    }
    if (file.kind !== 'image') {
        pdfResolution.requestPage({ region, file });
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
        (region: CompositionRegionKey, file: SourceFile) => setPicker({ region, file }),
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
        // A PDF that is already on a side was only chosen again: it stays.
        const isOwned = ownedFiles(compositionRef.current).some(({ id }) => id === picker.file.id);
        if (!isOwned) releaseFiles([picker.file]);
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

/** Opens one file and gives it to a region. */
export async function importIntoRegion(
    context: ImportContext,
    pdfResolution: ImportResolution,
    region: CompositionRegionKey,
    openFiles: () => Promise<OpenFilesResult>,
) {
    const { notifications, focusRegion, record } = context;
    if (!notifications.beginOpeningFiles()) return;
    try {
        applyImportResult(context, pdfResolution, region, await openFiles());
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

/** Gives a region the file dropped on it. A side holds one file, so a drop of several loads none. */
export async function dropIntoRegion(
    context: ImportContext,
    pdfResolution: ImportResolution,
    region: CompositionRegionKey,
    paths: string[],
    dropOneFileMessage: string,
) {
    if (paths.length > 1) {
        context.notifications.showToast('warning', dropOneFileMessage);
        return;
    }
    await importIntoRegion(context, pdfResolution, region, () =>
        context.documentSources.openFilesFromPaths(paths),
    );
}

function useSourceImport(
    context: AcquisitionContext,
    pdfResolution: ReturnType<typeof usePdfSourceResolution>,
    messages: { filterLabel: string; dropOneFile: string },
) {
    const { documentSources } = context;
    const { filterLabel } = messages;
    const chooseSource = useCallback(
        (region: CompositionRegionKey) =>
            importIntoRegion(context, pdfResolution, region, () =>
                documentSources.openFilesDialog(filterLabel, { multiple: false }),
            ),
        [context, documentSources, filterLabel, pdfResolution],
    );
    const importDroppedFiles = useCallback(
        (region: CompositionRegionKey, paths: string[]) =>
            dropIntoRegion(context, pdfResolution, region, paths, messages.dropOneFile),
        [context, messages.dropOneFile, pdfResolution],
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
}: {
    notifications: PageCompositionNotifications;
    compositionRef: RefObject<PageComposition>;
    regionRefs: Record<CompositionRegionKey, RefObject<HTMLElement | null>>;
    commit: (action: PageCompositionAction) => void;
    releaseFiles: (files: SourceFile[]) => void;
    focusRegion: (region: CompositionRegionKey) => void;
    setStatus: Dispatch<SetStateAction<string>>;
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
    const sourceImport = useSourceImport(context, pdfResolution, {
        filterLabel: t('dialogs.filters.documentsAndImages'),
        dropOneFile: t('pageComposition.region.dropOneFile'),
    });
    const dragRegion = useCompositionFileDrop({
        enabled: !notifications.isBusy,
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
