import { useState } from 'react';
import { useDocumentSourcesPort } from '@/capabilities/document-sources/source.port';
import { useFileDrag } from '@/shared/ui';

/** Hands over the files dropped on the window, and tells whether some are being dragged over it. */
export function useFileDrop(onDrop: (paths: string[]) => void): boolean {
    const documentSources = useDocumentSourcesPort();
    const [isDragOver, setIsDragOver] = useState(false);

    useFileDrag(documentSources.listenForFileDrag, (event) => {
        setIsDragOver(event.type === 'enter' || event.type === 'over');
        if (event.type === 'drop' && event.paths.length > 0) onDrop(event.paths);
    });

    return isDragOver;
}
