type OpenModal = { onKeyDown: (event: KeyboardEvent) => void };

/** The dialogs on screen, each over the ones before it. */
const openModals: OpenModal[] = [];

/**
 * The keys go to the dialog on top wherever the focus is: a click beside a dialog takes the focus
 * out of it. One listener serves every dialog, so that a key that closes one does not reach the
 * next.
 */
function forwardToTopModal(event: KeyboardEvent) {
    openModals.at(-1)?.onKeyDown(event);
}

/**
 * Puts a dialog over the ones already open. The function it returns takes the dialog away, and
 * tells whether it was the one on top.
 */
export function openModal(modal: OpenModal): () => boolean {
    if (openModals.length === 0) document.addEventListener('keydown', forwardToTopModal);
    openModals.push(modal);

    return () => {
        const wasOnTop = openModals.at(-1) === modal;
        openModals.splice(openModals.indexOf(modal), 1);
        if (openModals.length === 0) document.removeEventListener('keydown', forwardToTopModal);
        return wasOnTop;
    };
}

/** Whether a dialog covers the window. */
export function isModalOpen(): boolean {
    return openModals.length > 0;
}
