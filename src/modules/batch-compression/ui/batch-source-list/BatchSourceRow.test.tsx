/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, test, vi } from 'vitest';

import en from '@/shared/i18n/messages/en.json';
import it from '@/shared/i18n/messages/it.json';
import {
    type BatchFailureReason,
    type BatchFileResult,
    type BatchRefusal,
    type BatchSource,
    createBatchSources,
    type PickedBatchSource,
} from '../../model';
import { BatchSourceRow } from './BatchSourceRow';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, values?: { name?: string; count?: number }) => {
            if (key === 'fileList.remove') return `${key} ${values?.name}`;
            return key === 'fileList.pageCount' ? `${values?.count} pages` : key;
        },
        tp: (key: string, count: number) => `${key} ${count}`,
        locale: 'en',
    }),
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
    return sourceMarkup(source);
}

function sourceMarkup(source: BatchSource): string {
    return renderToStaticMarkup(
        createElement(BatchSourceRow, {
            source,
            busy: false,
            scrollRoot: null,
            onRemove: () => undefined,
        }),
    );
}

function pickedMarkup(picked: Partial<PickedBatchSource> & { name: string }): string {
    const [source] = createBatchSources(
        [{ path: `/source/${picked.name}`, originalBytes: 2_048, ...picked }],
        new Set(),
        () => 'picked',
    );
    return sourceMarkup(source);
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
            skipReason: 'animatedImage',
        });

        assert.match(markup, />batch\.skip\.animatedImage</);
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

describe('a batch row tells what is known about a file before it is compressed', () => {
    test.each([
        ['protectedPdf', 'locked.pdf', 'batch.skip.protectedPdf'],
        ['digitallySignedPdf', 'signed.pdf', 'batch.skip.digitallySignedPdf'],
        ['animatedImage', 'moving.webp', 'batch.skip.animatedImage'],
        ['unsupportedFormat', 'really-a-gif.png', 'batch.skip.unsupportedFormat'],
        ['sourceUnreadable', 'broken.pdf', 'batch.failure.sourceUnreadable'],
        ['sourceTooLarge', 'huge.png', 'batch.failure.sourceTooLarge'],
        ['sourceTooLarge', 'huge.pdf', 'batch.failure.pdfTooLarge'],
    ] as const satisfies readonly (readonly [BatchRefusal, string, string])[])(
        'refused as %s, %s is already marked as skipped with its reason',
        (refusal, name, reason) => {
            const markup = pickedMarkup({ name, refusal });

            assert.match(markup, />batch\.status\.skipped</);
            assert.ok(markup.includes(`>${reason}<`), markup);
        },
    );

    test('a PDF shows its pages beside its size, and only its size when they are not known', () => {
        assert.match(pickedMarkup({ name: 'known.pdf', pageCount: 12 }), />2\.0 KB · 12 pages</);
        assert.match(pickedMarkup({ name: 'unknown.pdf' }), />2\.0 KB</);
    });
});

test('a PDF that came out says how many of its images could not be optimized', () => {
    const [source] = createBatchSources(
        [{ path: '/source/scan.pdf', name: 'scan.pdf', originalBytes: 1_000 }],
        new Set(),
        () => 'scan',
    );
    const markup = (imagesNotOptimized?: number) =>
        sourceMarkup({
            ...source,
            state: 'compressed',
            result: {
                sourceId: 'scan',
                sourcePath: '/source/scan.pdf',
                outputPath: '/output/scan.pdf',
                status: 'compressed',
                originalBytes: 1_000,
                outputBytes: 600,
                imagesNotOptimized,
            },
        });

    assert.match(markup(3), />batch\.result\.imagesNotOptimized 3</);
    assert.match(markup(3), />batch\.status\.compressed</);
    assert.doesNotMatch(markup(), /imagesNotOptimized/);
});

test('the remove button says which file it removes', () => {
    const markup = rowMarkup({
        sourceId: 'photo',
        sourcePath: '/source/photo.png',
        status: 'failed',
        failureReason: 'sourceUnreadable',
    });

    assert.match(
        markup,
        /title="fileList\.remove photo\.png" aria-label="fileList\.remove photo\.png"/,
    );
});
