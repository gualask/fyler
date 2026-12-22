import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import type { SourceFile } from '@/capabilities/document-sources';
import { EMPTY_PAGE_COMPOSITION, type PageComposition, pageCompositionReducer } from '../model';
import type { PageCompositionPort } from './page-composition.port';
import { runPageCompositionExport } from './page-composition-export.hook';

type Recorded = { category: string; severity: string; message: string; metadata?: unknown };

function image(id: string): SourceFile {
    return {
        id,
        kind: 'image',
        name: `${id}.png`,
        originalPath: `/tmp/${id}.png`,
        byteSize: 1,
        pageCount: 1,
    };
}

function filledComposition(): PageComposition {
    const front = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
        type: 'assign',
        region: 'top',
        source: { kind: 'image', file: image('front') },
    });
    return pageCompositionReducer(front, {
        type: 'assign',
        region: 'bottom',
        source: { kind: 'image', file: image('back') },
    });
}

async function exportOnce({
    composition = filledComposition(),
    outputPath = '/out/card.pdf',
    exportComposition = async () => ({}),
}: {
    composition?: PageComposition;
    outputPath?: string;
    exportComposition?: () => Promise<unknown>;
} = {}) {
    const recorded: Recorded[] = [];
    const shown: unknown[] = [];
    const calls = { completed: 0, progressCompleted: 0, finished: 0 };
    await runPageCompositionExport({
        composition,
        settings: { outputFormat: 'pdf', preset: 'balanced', jpegQuality: 90 },
        compositionPort: {
            selectOutput: async () => outputPath,
            exportComposition,
        } as unknown as PageCompositionPort,
        notifications: {
            isBusy: false,
            beginOpeningFiles: () => true,
            finishOpeningFiles: () => undefined,
            beginPageComposition: () => true,
            completePageComposition: () => {
                calls.progressCompleted += 1;
            },
            finishPageComposition: () => {
                calls.finished += 1;
            },
            showExportCompleted: () => {
                calls.completed += 1;
            },
            showError: (error) => {
                shown.push(error);
            },
            showToast: () => undefined,
        },
        record: (entry) => {
            recorded.push(entry);
        },
        t: (key) => key,
    });
    return { recorded, shown, calls };
}

describe('a front/back export leaves a trace for a support report', () => {
    test('a finished export records its start, with the settings used, and its end', async () => {
        const { recorded, calls } = await exportOnce();

        assert.deepEqual(recorded, [
            {
                category: 'export',
                severity: 'info',
                message: 'Page composition export started',
                metadata: {
                    outputFormat: 'pdf',
                    preset: 'balanced',
                    jpegQuality: 90,
                    layout: 'a4-stacked-halves',
                },
            },
            {
                category: 'export',
                severity: 'info',
                message: 'Page composition export completed',
            },
        ]);
        assert.equal(calls.completed, 1);
        assert.equal(calls.progressCompleted, 1);
    });

    test('a failed export records its cause, without the path, and still shows the error', async () => {
        const failure = new Error("Failed to write '/Users/alice/Private Documents/card.pdf'");
        const { recorded, shown, calls } = await exportOnce({
            exportComposition: () => Promise.reject(failure),
        });

        assert.deepEqual(recorded.at(-1), {
            category: 'export',
            severity: 'error',
            message: "Page composition export failed: Failed to write '<path>'",
        });
        assert.deepEqual(shown, [failure]);
        assert.equal(calls.completed, 0);
        assert.equal(calls.progressCompleted, 0);
        assert.equal(calls.finished, 1);
    });

    test('a page of a PDF that cannot be read goes by the name of its PDF, on screen only', async () => {
        const composition = pageCompositionReducer(filledComposition(), {
            type: 'assign',
            region: 'bottom',
            source: {
                kind: 'pdf-page',
                file: { ...image('pdf'), kind: 'pdf', name: 'identity-card.pdf' },
                pageNum: 2,
                rasterFile: { ...image('raster'), name: 'PDF page raster.jpg' },
            },
        });
        const { recorded, shown } = await exportOnce({
            composition,
            exportComposition: () =>
                Promise.reject({ code: 'source_unreadable', meta: { fileId: 'raster' } }),
        });

        assert.deepEqual(shown, [
            {
                code: 'source_unreadable',
                message: undefined,
                meta: { fileId: 'raster', name: 'identity-card.pdf' },
            },
        ]);
        assert.ok(!JSON.stringify(recorded).includes('identity-card'));
    });

    test('an export the user gives up on records nothing', async () => {
        const { recorded } = await exportOnce({ outputPath: '' });

        assert.deepEqual(recorded, []);
    });

    test('an incomplete composition records nothing', async () => {
        const { recorded } = await exportOnce({ composition: EMPTY_PAGE_COMPOSITION });

        assert.deepEqual(recorded, []);
    });
});
