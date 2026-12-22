import { useCallback } from 'react';
import type { OpenFilesResult, SourceFile } from '@/capabilities/document-sources';
import type { AddFiles } from '../source-import';

export function useWorkspaceImportActions({
    applyFilesAddedUi,
    addSourceFiles,
    resolveImportResult,
    handleSessionFilesAdded,
}: {
    applyFilesAddedUi: (files: Pick<SourceFile, 'id' | 'kind'>[]) => void;
    addSourceFiles: (newFiles: SourceFile[]) => SourceFile[];
    resolveImportResult: (result: OpenFilesResult) => Promise<SourceFile[]>;
    handleSessionFilesAdded: (addedFiles: SourceFile[]) => void;
}) {
    const applySelectionAfterAdd = useCallback(
        (addedFiles: SourceFile[]) => {
            applyFilesAddedUi(addedFiles);
        },
        [applyFilesAddedUi],
    );

    const commitImportedFiles = useCallback(
        (newFiles: SourceFile[]) => {
            const addedFiles = addSourceFiles(newFiles);
            handleSessionFilesAdded(addedFiles);
            applySelectionAfterAdd(addedFiles);
            return addedFiles;
        },
        [addSourceFiles, applySelectionAfterAdd, handleSessionFilesAdded],
    );

    const acceptFiles = useCallback(
        async (result: OpenFilesResult) => {
            const resolvedFiles = await resolveImportResult(result);
            return commitImportedFiles(resolvedFiles);
        },
        [commitImportedFiles, resolveImportResult],
    );

    const addFiles: AddFiles = useCallback(
        async (openFiles, { onImportReady }) => {
            const result = await openFiles();
            // Protected PDFs ask for their password after the progress window closes.
            onImportReady();
            const addedFiles = await acceptFiles(result);
            return { files: addedFiles, skippedErrors: result.skippedErrors };
        },
        [acceptFiles],
    );

    return { addFiles };
}
