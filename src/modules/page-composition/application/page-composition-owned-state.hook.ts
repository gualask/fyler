import { useCallback, useEffect, useReducer, useRef } from 'react';

import type { SourceFile } from '@/capabilities/document-sources';
import { useDocumentSourcesPort } from '@/capabilities/document-sources/source.port';
import { usePdfCache } from '@/infrastructure/pdfjs';
import {
    EMPTY_PAGE_COMPOSITION,
    ownedFiles,
    ownedSourceIds,
    type PageComposition,
    type PageCompositionAction,
    pageCompositionReducer,
    releasedSourceIds,
} from '../model';

export function useOwnedComposition() {
    const documentSources = useDocumentSourcesPort();
    const pdfCache = usePdfCache();
    const [composition, dispatch] = useReducer(pageCompositionReducer, EMPTY_PAGE_COMPOSITION);
    const compositionRef = useRef(composition);
    compositionRef.current = composition;
    const releaseFiles = useCallback(
        (files: SourceFile[]) => {
            if (files.length === 0) return;
            for (const file of files) {
                if (file.kind === 'pdf') pdfCache.releaseFile(file.id);
            }
            void documentSources.releaseSources(files.map((file) => file.id));
        },
        [documentSources, pdfCache],
    );
    const releaseFilesRef = useRef(releaseFiles);
    releaseFilesRef.current = releaseFiles;
    const commit = useCallback(
        (action: PageCompositionAction) => {
            const before = compositionRef.current;
            const after = pageCompositionReducer(before, action);
            const released = new Set(releasedSourceIds(before, after));
            releaseFiles(ownedFiles(before).filter((file) => released.has(file.id)));
            compositionRef.current = after;
            dispatch(action);
        },
        [releaseFiles],
    );
    const discardComposition = useCallback(() => {
        const files = ownedFiles(compositionRef.current);
        compositionRef.current = EMPTY_PAGE_COMPOSITION;
        dispatch({ type: 'reset' });
        releaseFiles(files);
    }, [releaseFiles]);
    useEffect(
        () => () => {
            const files = ownedFiles(compositionRef.current);
            compositionRef.current = EMPTY_PAGE_COMPOSITION;
            releaseFilesRef.current(files);
        },
        [],
    );
    return { composition, compositionRef, commit, releaseFiles, discardComposition };
}

export function hasOwnedCompositionSources(composition: PageComposition): boolean {
    return ownedSourceIds(composition).length > 0;
}
