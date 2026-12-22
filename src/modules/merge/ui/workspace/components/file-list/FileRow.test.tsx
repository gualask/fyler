/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { test, vi } from 'vitest';

import type { TranslationKey } from '@/shared/i18n';
import type { InterpolationValues } from '@/shared/i18n/i18n.resources';
import { translate } from '@/shared/i18n/i18n.translate';
import en from '@/shared/i18n/messages/en.json';
import { FileRow } from './FileRow';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({
        locale: 'en',
        t: (key: TranslationKey, values?: InterpolationValues) => translate(en, key, values),
    }),
}));

test('the remove button says which file it removes', () => {
    const markup = renderToStaticMarkup(
        createElement(FileRow, {
            file: {
                id: 'contract',
                originalPath: '/source/contract.pdf',
                name: 'contract.pdf',
                byteSize: 1_000,
                pageCount: 3,
                kind: 'pdf',
            },
            selected: false,
            onSelect: () => undefined,
            onRemove: () => undefined,
        }),
    );

    assert.match(markup, /title="Remove contract\.pdf" aria-label="Remove contract\.pdf"/);
});
