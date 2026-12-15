import { useCallback, useEffect, useRef, useState } from 'react';
import { ordersMatch, resolveReorderCommit } from './motion-reorder-session';

type ReorderSession = {
    activeId: string;
    originalOrder: string[];
    draftOrder: string[];
};

type Options = {
    sourceOrder: string[];
    onCommit: (fromId: string, toId: string) => void;
    onCommitted: (position: number) => void;
    onStarted: () => void;
};

export function useMotionReorderSession({
    sourceOrder,
    onCommit,
    onCommitted,
    onStarted,
}: Options) {
    const [session, setSession] = useState<ReorderSession | null>(null);
    const sessionRef = useRef<ReorderSession | null>(null);
    // True from the start of a pointer drag to its end, also once its session has been dropped.
    const isPointerDragRef = useRef(false);

    const clearSession = useCallback(() => {
        sessionRef.current = null;
        setSession(null);
    }, []);

    const commit = useCallback(
        (originalOrder: readonly string[], finalOrder: readonly string[], movedId: string) => {
            const resolved = resolveReorderCommit(originalOrder, finalOrder, movedId);
            if (!resolved) return;

            onCommit(resolved.fromId, resolved.toId);
            onCommitted(resolved.position);
        },
        [onCommit, onCommitted],
    );

    const start = useCallback(
        (activeId: string) => {
            isPointerDragRef.current = true;
            const nextSession: ReorderSession = {
                activeId,
                originalOrder: [...sourceOrder],
                draftOrder: [...sourceOrder],
            };
            sessionRef.current = nextSession;
            setSession(nextSession);
            onStarted();
        },
        [onStarted, sourceOrder],
    );

    // Motion reports every step of a move. The steps of a pointer drag only shape the draft, which
    // is committed once when the drag ends. A keyboard move has no drag around it, so each of its
    // steps is committed as it comes.
    const update = useCallback(
        (nextOrder: string[], movedId: string) => {
            const current = sessionRef.current;
            if (!current) {
                if (!isPointerDragRef.current) commit(sourceOrder, nextOrder, movedId);
                return;
            }
            if (ordersMatch(current.draftOrder, nextOrder)) return;

            const nextSession = { ...current, draftOrder: [...nextOrder] };
            sessionRef.current = nextSession;
            setSession(nextSession);
        },
        [commit, sourceOrder],
    );

    const finish = useCallback(() => {
        const current = sessionRef.current;
        isPointerDragRef.current = false;
        clearSession();
        if (!current) return;

        commit(current.originalOrder, current.draftOrder, current.activeId);
    }, [clearSession, commit]);

    const cancel = useCallback(() => {
        isPointerDragRef.current = false;
        clearSession();
    }, [clearSession]);

    useEffect(() => {
        const current = sessionRef.current;
        if (current && !ordersMatch(current.originalOrder, sourceOrder)) {
            clearSession();
        }
    }, [clearSession, sourceOrder]);

    return {
        activeId: session?.activeId ?? null,
        order: session?.draftOrder ?? sourceOrder,
        start,
        update,
        finish,
        cancel,
    };
}
