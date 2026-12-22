import { useEffect, useEffectEvent } from 'react';

import { isModalOpen } from './open-modals';

type DragLeave = { type: 'leave' };

/**
 * What a drag over the window looks like to what is under a dialog: as if it had left. Nothing
 * there hints at a drop, and a drop does nothing.
 */
export function uncoveredDrag<Event>(event: Event): Event | DragLeave {
    return isModalOpen() ? { type: 'leave' } : event;
}

/** Follows the files dragged over the window, as long as no dialog covers it. */
export function useFileDrag<Event>(
    listen: (listener: (event: Event) => void) => () => void,
    onDrag: (event: Event | DragLeave) => void,
) {
    const handleDrag = useEffectEvent((event: Event) => onDrag(uncoveredDrag(event)));
    useEffect(() => listen(handleDrag), [listen]);
}
