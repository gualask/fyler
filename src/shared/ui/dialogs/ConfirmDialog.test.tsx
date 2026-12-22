import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { test, vi } from 'vitest';

import { ConfirmDialog } from './ConfirmDialog';

vi.mock('@/shared/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

test('a confirmation is announced with its question and offers to cancel first', () => {
    const markup = renderToStaticMarkup(
        createElement(ConfirmDialog, {
            title: 'Leave?',
            description: 'The list is lost.',
            confirmLabel: 'Leave',
            onCancel: () => undefined,
            onConfirm: () => undefined,
        }),
    );

    const [, titleId] = markup.match(/aria-labelledby="([^"]+)"/) ?? [];
    const [, descriptionId] = markup.match(/aria-describedby="([^"]+)"/) ?? [];
    assert.match(markup, /role="alertdialog" aria-modal="true"/);
    assert.ok(markup.includes(`<h2 id="${titleId}"`));
    assert.ok(markup.includes(`<p id="${descriptionId}"`));
    // The first button is the one that takes the focus.
    assert.deepEqual(
        [...markup.matchAll(/<button[^>]*>([^<]+)</g)].map(([, label]) => label),
        ['dialogs.cancel', 'Leave'],
    );
});
