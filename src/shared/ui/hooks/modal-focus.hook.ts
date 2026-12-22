import { type RefObject, useEffect, useEffectEvent } from 'react';

import { openModal } from './open-modals';

const FOCUSABLE_SELECTOR = [
    'a[href]',
    'button:not([disabled])',
    'input:not([disabled])',
    'select:not([disabled])',
    'textarea:not([disabled])',
    '[tabindex]:not([tabindex="-1"])',
].join(', ');

function getFocusableElements(container: HTMLElement): HTMLElement[] {
    return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
        (element) => !element.hasAttribute('disabled') && !element.getAttribute('aria-hidden'),
    );
}

function currentFocusedElement() {
    return document.activeElement instanceof HTMLElement ? document.activeElement : null;
}

function focusInitialElement(container: HTMLElement) {
    const focusables = getFocusableElements(container);
    (focusables[0] ?? container).focus();
}

function backwardTabTarget(
    focusables: HTMLElement[],
    activeElement: HTMLElement | null,
    container: HTMLElement,
) {
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    return activeElement === first || !activeElement || !container.contains(activeElement)
        ? last
        : null;
}

function forwardTabTarget(
    focusables: HTMLElement[],
    activeElement: HTMLElement | null,
    container: HTMLElement,
) {
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    return activeElement === last || !activeElement || !container.contains(activeElement)
        ? first
        : null;
}

function tabFocusTarget(event: KeyboardEvent, container: HTMLElement) {
    const focusables = getFocusableElements(container);
    if (focusables.length === 0) return container;

    const activeElement = currentFocusedElement();
    return event.shiftKey
        ? backwardTabTarget(focusables, activeElement, container)
        : forwardTabTarget(focusables, activeElement, container);
}

function handleModalKeyDown(
    event: KeyboardEvent,
    container: HTMLElement,
    onEscape: (() => void) | undefined,
) {
    if (event.key === 'Escape') {
        onEscape?.();
        return;
    }

    if (event.key !== 'Tab') return;

    const focusTarget = tabFocusTarget(event, container);
    if (!focusTarget) return;

    event.preventDefault();
    focusTarget.focus();
}

interface Options {
    active?: boolean;
    containerRef: RefObject<HTMLElement | null>;
    onEscape?: () => void;
}

/**
 * Makes an element the dialog on top while it is `active`: it takes the focus and keeps it, Esc
 * calls `onEscape`, and the focus goes back where it was once the dialog closes. Every dialog uses
 * it, which is also how the rest of the window knows that it is covered.
 */
export function useModalFocus({ active = true, containerRef, onEscape }: Options) {
    const handleKeyDown = useEffectEvent((event: KeyboardEvent, container: HTMLElement) =>
        handleModalKeyDown(event, container, onEscape),
    );

    useEffect(() => {
        if (!active) return;

        const containerEl = containerRef.current;
        if (!(containerEl instanceof HTMLElement)) return;
        const container = containerEl;

        const previousFocus = currentFocusedElement();
        const frame = window.requestAnimationFrame(() => {
            focusInitialElement(container);
        });

        const closeModal = openModal({ onKeyDown: (event) => handleKeyDown(event, container) });

        return () => {
            window.cancelAnimationFrame(frame);
            const wasOnTop = closeModal();
            if (wasOnTop && previousFocus?.isConnected) {
                previousFocus.focus();
            }
        };
    }, [active, containerRef]);
}
