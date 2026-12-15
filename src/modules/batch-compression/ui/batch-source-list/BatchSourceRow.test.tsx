/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, test, vi } from 'vitest';

import en from '@/shared/i18n/messages/en.json';
import it from '@/shared/i18n/messages/it.json';
import type { BatchFailureReason, BatchFileResult, BatchSource } from '../../model';
import { BatchSourceRow } from './BatchSourceRow';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key, locale: 'en' }),
}));

vi.mock('./BatchSourceThumbnail', () => ({
    BatchSourceThumbnail: () => null,
}));

const FAILURE_REASONS = [
    'sourceUnreadable',
    'sourceTooLarge',
    'outputNotWritten',
    'compressionFailed',
    'runFailed',
] as const satisfies readonly BatchFailureReason[];

function rowMarkup(result: BatchFileResult): string {
    const source: BatchSource = {
        id: 'photo',
        path: '/source/photo.png',
        name: 'photo.png',
        kind: 'image',
        pickedOriginalBytes: 1_000,
        state: result.status,
        result,
    };
    return renderToStaticMarkup(
        createElement(BatchSourceRow, {
            source,
            busy: false,
            scrollRoot: null,
            onRemove: () => undefined,
        }),
    );
}

describe('a batch row explains a file that did not come out', () => {
    test.each(FAILURE_REASONS)('a file that failed as %s shows its translated reason', (reason) => {
        const markup = rowMarkup({
            sourceId: 'photo',
            sourcePath: '/source/photo.png',
            status: 'failed',
            failureReason: reason,
        });

        assert.match(markup, new RegExp(`>batch\\.failure\\.${reason}<`));
    });

    test.each(FAILURE_REASONS)('the reason %s has a text in every language', (reason) => {
        const key = `batch.failure.${reason}`;
        const texts = [en, it].map((messages) => (messages as Record<string, string>)[key]);

        assert.ok(texts.every((text) => typeof text === 'string' && text.length > 0));
        assert.notEqual(texts[0], texts[1]);
    });

    test('a skipped file still shows why it was skipped', () => {
        const markup = rowMarkup({
            sourceId: 'photo',
            sourcePath: '/source/photo.png',
            status: 'skipped',
            skipReason: 'animatedWebP',
        });

        assert.match(markup, />batch\.skip\.animatedWebP</);
    });

    test('a file that came out shows no reason', () => {
        const markup = rowMarkup({
            sourceId: 'photo',
            sourcePath: '/source/photo.png',
            outputPath: '/output/photo.jpg',
            status: 'compressed',
            originalBytes: 1_000,
            outputBytes: 600,
        });

        assert.doesNotMatch(markup, /batch\.(failure|skip)\./);
    });
});
