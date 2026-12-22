import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
    appNotificationsReducer,
    initialAppNotificationsState,
} from './app-notifications.reducer.js';

test('stores merge progress in loading state', () => {
    const preparing = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-operation-preparing',
        operation: 'merge',
    });
    const state = appNotificationsReducer(preparing, {
        type: 'show-operation-progress',
        payload: {
            version: 1,
            operation: 'merge',
            phase: 'merging-pages',
            percentage: 42,
        },
    });

    assert.deepEqual(state, {
        status: null,
        loading: {
            kind: 'operation-progress',
            operation: 'merge',
            phase: 'merging-pages',
            percentage: 42,
        },
        completedOperation: null,
    });
});

test('stores and finishes page-composition progress independently', () => {
    const preparing = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-operation-preparing',
        operation: 'page-composition',
    });
    const composing = appNotificationsReducer(preparing, {
        type: 'show-operation-progress',
        payload: {
            version: 1,
            operation: 'page-composition',
            phase: 'composing',
            percentage: 60,
        },
    });
    assert.deepEqual(composing.loading, {
        kind: 'operation-progress',
        operation: 'page-composition',
        phase: 'composing',
        percentage: 60,
    });
    assert.equal(
        appNotificationsReducer(composing, {
            type: 'finish-operation',
            operation: 'page-composition',
            completed: false,
        }).loading,
        null,
    );
});

test('stores monotonic file progress while an import is active', () => {
    const opening = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-opening-files',
    });
    const progressed = appNotificationsReducer(opening, {
        type: 'show-import-progress',
        completed: 4,
        total: 7,
    });
    const outOfOrder = appNotificationsReducer(progressed, {
        type: 'show-import-progress',
        completed: 3,
        total: 7,
    });

    assert.deepEqual(outOfOrder.loading, {
        kind: 'opening-files',
        completed: 4,
        total: 7,
    });
});

test('ignores stale file progress after the import loader closes', () => {
    const state = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-import-progress',
        completed: 7,
        total: 7,
    });

    assert.equal(state, initialAppNotificationsState);
});

test('finishes only the file import loader', () => {
    const mergeState = {
        status: null,
        loading: {
            kind: 'operation-progress' as const,
            operation: 'merge' as const,
            phase: 'saving' as const,
            percentage: 90,
        },
        completedOperation: null,
    };

    assert.equal(appNotificationsReducer(mergeState, { type: 'finish-opening-files' }), mergeState);
});

test('does not replace an active import with merge progress', () => {
    const opening = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-opening-files',
    });
    const preparing = appNotificationsReducer(opening, {
        type: 'show-operation-preparing',
        operation: 'merge',
    });
    const progressed = appNotificationsReducer(opening, {
        type: 'show-operation-progress',
        payload: {
            version: 1,
            operation: 'merge',
            phase: 'merging-pages',
            percentage: 42,
        },
    });

    assert.equal(preparing, opening);
    assert.equal(progressed, opening);
});

test('does not replace an active merge with a file import', () => {
    const merging = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-operation-preparing',
        operation: 'merge',
    });

    assert.equal(appNotificationsReducer(merging, { type: 'show-opening-files' }), merging);
});

test('finishes only the merge loader', () => {
    const opening = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-opening-files',
    });

    assert.equal(
        appNotificationsReducer(opening, {
            type: 'finish-operation',
            operation: 'merge',
            completed: true,
        }),
        opening,
    );
});

test('shows an error status message', () => {
    const state = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-error',
        message: 'Boom',
    });

    assert.deepEqual(state, {
        status: { kind: 'error', message: 'Boom' },
        loading: null,
        completedOperation: null,
    });
});

test('clears status without touching loading', () => {
    const state = appNotificationsReducer(
        {
            status: { kind: 'toast', tone: 'success', message: 'Done' },
            loading: { kind: 'opening-files' },
            completedOperation: null,
        },
        { type: 'clear-status' },
    );

    assert.deepEqual(state, {
        status: null,
        loading: { kind: 'opening-files' },
        completedOperation: null,
    });
});

test('finishes merge loading without touching status', () => {
    const state = appNotificationsReducer(
        {
            status: { kind: 'export-completed', result: null },
            loading: {
                kind: 'operation-progress',
                operation: 'merge',
                phase: 'merging-pages',
                percentage: 88,
            },
            completedOperation: null,
        },
        { type: 'finish-operation', operation: 'merge', completed: false },
    );

    assert.deepEqual(state, {
        status: { kind: 'export-completed', result: null },
        loading: null,
        completedOperation: null,
    });
});

function mergeInProgress(percentage: number) {
    const preparing = appNotificationsReducer(initialAppNotificationsState, {
        type: 'show-operation-preparing',
        operation: 'merge',
    });
    return appNotificationsReducer(preparing, {
        type: 'show-operation-progress',
        payload: { version: 1, operation: 'merge', phase: 'optimizing-images', percentage },
    });
}

test('a completed merge closes on a full bar even when its last progress was lower', () => {
    const state = appNotificationsReducer(mergeInProgress(80), {
        type: 'finish-operation',
        operation: 'merge',
        completed: true,
    });

    assert.equal(state.loading, null);
    assert.deepEqual(state.completedOperation, {
        kind: 'operation-progress',
        operation: 'merge',
        phase: 'saving',
        percentage: 100,
    });
});

test('a failed merge does not close on a full bar', () => {
    const state = appNotificationsReducer(mergeInProgress(80), {
        type: 'finish-operation',
        operation: 'merge',
        completed: false,
    });

    assert.equal(state.loading, null);
    assert.equal(state.completedOperation, null);
});

test('the next task forgets the operation that completed before it', () => {
    const completed = appNotificationsReducer(mergeInProgress(80), {
        type: 'finish-operation',
        operation: 'merge',
        completed: true,
    });

    for (const action of [
        { type: 'show-opening-files' } as const,
        { type: 'show-operation-preparing', operation: 'page-composition' } as const,
    ]) {
        assert.equal(appNotificationsReducer(completed, action).completedOperation, null);
    }
});
