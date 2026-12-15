/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, test, vi } from 'vitest';

import { ProtectedPdfPasswordDialog } from './ProtectedPdfPasswordDialog';
import type { PasswordDialogError, ProtectedPdfPasswordDialogState } from './password-dialog.types';

const language = vi.hoisted(() => ({ locale: 'en' }));

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key, locale: language.locale }),
}));

function dialogMarkup(overrides: Partial<ProtectedPdfPasswordDialogState> = {}): string {
    const state: ProtectedPdfPasswordDialogState = {
        open: true,
        file: { originalPath: '/tmp/locked.pdf', name: 'locked.pdf', byteSize: 2_048 },
        currentIndex: 1,
        totalCount: 1,
        password: '',
        error: null,
        isChecking: false,
        tryForRemaining: false,
        onPasswordChange: () => undefined,
        onTryForRemainingChange: () => undefined,
        onSubmit: () => undefined,
        onSkipCurrent: () => undefined,
        onSkipAll: () => undefined,
        ...overrides,
    };
    return renderToStaticMarkup(createElement(ProtectedPdfPasswordDialog, { state }));
}

const ERROR_TEXTS = {
    'invalid-password': 'protectedPdf.invalidPassword',
    'unlock-failed': 'protectedPdf.unlockFailed',
    'previous-password-failed': 'protectedPdf.previousPasswordFailed',
} as const satisfies Record<PasswordDialogError, string>;

describe('the protected PDF password dialog', () => {
    test.each(Object.entries(ERROR_TEXTS))(
        'says %s with its own text and no other',
        (error, text) => {
            const markup = dialogMarkup({ error: error as PasswordDialogError });

            assert.match(markup, new RegExp(`>${text.replace('.', '\\.')}<`));
            for (const other of Object.values(ERROR_TEXTS)) {
                if (other !== text)
                    assert.doesNotMatch(markup, new RegExp(other.replace('.', '\\.')));
            }
        },
    );

    test('shows no error before an attempt', () => {
        const markup = dialogMarkup();

        for (const text of Object.values(ERROR_TEXTS)) {
            assert.doesNotMatch(markup, new RegExp(text.replace('.', '\\.')));
        }
    });

    test('names the file it asks the password for', () => {
        assert.match(dialogMarkup(), />locked\.pdf</);
    });

    test("writes the file's size the way the user's language does", () => {
        const file = { originalPath: '/tmp/locked.pdf', name: 'locked.pdf', byteSize: 2_621_440 };

        language.locale = 'it';
        const italian = dialogMarkup({ file });
        language.locale = 'en';
        const english = dialogMarkup({ file });

        assert.match(italian, />2,5 MB</);
        assert.match(english, />2\.5 MB</);
    });

    test('offers nothing about other files when it asks for one file', () => {
        const markup = dialogMarkup({ currentIndex: 1, totalCount: 1 });

        assert.match(markup, />protectedPdf\.skipFile</);
        assert.doesNotMatch(markup, /protectedPdf\.skipAll/);
        assert.doesNotMatch(markup, /protectedPdf\.tryForRemaining/);
    });

    test('offers to skip or try the password on the files that remain', () => {
        const markup = dialogMarkup({ currentIndex: 1, totalCount: 3 });

        assert.match(markup, />protectedPdf\.skipAll</);
        assert.match(markup, />protectedPdf\.tryForRemaining</);
    });

    test('renders nothing while closed', () => {
        assert.equal(dialogMarkup({ open: false, file: null }), '');
    });
});
