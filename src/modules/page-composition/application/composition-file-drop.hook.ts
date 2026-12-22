import { type RefObject, useEffect, useState } from 'react';

import type {
    DocumentSourcesPort,
    FileDragPosition,
} from '@/capabilities/document-sources/source.port';
import { useFileDrag } from '@/shared/ui';
import type { CompositionRegionKey } from '../model';

function regionAtPosition(
    position: FileDragPosition,
    regionRefs: Record<CompositionRegionKey, RefObject<HTMLElement | null>>,
): CompositionRegionKey | null {
    for (const region of ['top', 'bottom'] as const) {
        const rect = regionRefs[region].current?.getBoundingClientRect();
        if (
            rect &&
            position.x >= rect.left &&
            position.x <= rect.right &&
            position.y >= rect.top &&
            position.y <= rect.bottom
        ) {
            return region;
        }
    }
    return null;
}

export function useCompositionFileDrop({
    enabled,
    listen,
    regionRefs,
    onDrop,
}: {
    enabled: boolean;
    listen: DocumentSourcesPort['listenForFileDrag'];
    regionRefs: Record<CompositionRegionKey, RefObject<HTMLElement | null>>;
    onDrop: (region: CompositionRegionKey, paths: string[]) => void;
}) {
    const [dragRegion, setDragRegion] = useState<CompositionRegionKey | null>(null);

    useEffect(() => {
        if (!enabled) setDragRegion(null);
    }, [enabled]);

    useFileDrag(listen, (event) => {
        if (event.type === 'leave' || !enabled) {
            setDragRegion(null);
            return;
        }
        const region = regionAtPosition(event.position, regionRefs);
        if (event.type !== 'drop') {
            setDragRegion(region);
            return;
        }
        setDragRegion(null);
        if (region && event.paths.length > 0) onDrop(region, event.paths);
    });

    return dragRegion;
}
