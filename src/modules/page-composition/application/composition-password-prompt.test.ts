import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import type { PasswordProtectedFile, SourceFile } from '@/capabilities/document-sources';
import {
    attemptUnlock,
    EMPTY_PASSWORD_ENTRY,
    passwordDialogState,
    unlockAttemptEvent,
} from './composition-password-prompt';

const LOCKED: PasswordProtectedFile = {
    originalPath: '/tmp/locked.pdf',
    name: 'locked.pdf',
    byteSize: 2_048,
};

const UNLOCKED: SourceFile = {
    id: 'unlocked',
    originalPath: '/tmp/locked.pdf',
    name: 'locked.pdf',
    byteSize: 2_048,
    pageCount: 2,
    kind: 'pdf',
};

const NO_HANDLERS = {
    onPasswordChange: () => undefined,
    onSubmit: () => undefined,
    onCancel: () => undefined,
};

describe('unlocking the protected PDF a region asks for', () => {
    test('a wrong password is reported as a wrong password', async () => {
        const attempt = await attemptUnlock(LOCKED, 'guess', () =>
            Promise.reject({ code: 'invalid_pdf_password' }),
        );

        assert.deepEqual(attempt, { unlocked: false, error: 'invalid-password' });
    });

    test('a PDF that does not open for another reason is not blamed on the password', async () => {
        const attempt = await attemptUnlock(LOCKED, 'right', () =>
            Promise.reject({ code: 'open_pdf_failed' }),
        );

        assert.deepEqual(attempt, { unlocked: false, error: 'unlock-failed' });
    });

    test('the typed password is tried on the file that was asked for', async () => {
        const calls: Array<[string, string]> = [];
        const attempt = await attemptUnlock(LOCKED, 'right', (path, password) => {
            calls.push([path, password]);
            return Promise.resolve(UNLOCKED);
        });

        assert.deepEqual(calls, [['/tmp/locked.pdf', 'right']]);
        assert.deepEqual(attempt, { unlocked: true, source: UNLOCKED });
    });
});

describe('the password dialog of a region', () => {
    test('is closed while no protected PDF is waiting', () => {
        const state = passwordDialogState(null, EMPTY_PASSWORD_ENTRY, NO_HANDLERS);

        assert.equal(state.open, false);
        assert.equal(state.file, null);
    });

    test('asks for one file, with nothing remaining after it', () => {
        const state = passwordDialogState(
            { region: 'top', file: LOCKED },
            { password: 'guess', error: 'unlock-failed', isChecking: false },
            NO_HANDLERS,
        );

        assert.equal(state.open, true);
        assert.equal(state.file, LOCKED);
        assert.equal(state.currentIndex, state.totalCount);
        assert.equal(state.password, 'guess');
        assert.equal(state.error, 'unlock-failed');
    });

    test('leaving the dialog cancels the request, whichever way it is left', () => {
        let cancelled = 0;
        const state = passwordDialogState(
            { region: 'bottom', file: LOCKED },
            EMPTY_PASSWORD_ENTRY,
            {
                ...NO_HANDLERS,
                onCancel: () => {
                    cancelled += 1;
                },
            },
        );

        state.onSkipCurrent();
        state.onSkipAll();

        assert.equal(cancelled, 2);
    });
});

describe('an unlock attempt leaves a trace for a support report', () => {
    test('an opened PDF is recorded as unlocked', () => {
        assert.deepEqual(unlockAttemptEvent({ unlocked: true, source: UNLOCKED }), {
            category: 'files',
            severity: 'info',
            message: 'Password-protected PDF unlocked',
        });
    });

    test('a wrong password is recorded as a warning', () => {
        assert.deepEqual(unlockAttemptEvent({ unlocked: false, error: 'invalid-password' }), {
            category: 'files',
            severity: 'warn',
            message: 'Password-protected PDF unlock failed',
        });
    });

    test('a PDF that does not open for another reason is recorded as an error', () => {
        assert.deepEqual(unlockAttemptEvent({ unlocked: false, error: 'unlock-failed' }), {
            category: 'files',
            severity: 'error',
            message: 'Password-protected PDF unlock failed',
        });
    });
});
