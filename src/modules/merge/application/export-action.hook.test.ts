import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import type { SourceFile } from '@/capabilities/document-sources';
import type { MergeResult } from '../model/merge.types';
import { runMergeExport } from './export-action.hook';
import type { MergeNotificationsApi } from './notifications.port';

const CONTRACT: SourceFile = {
    id: 'source-1',
    kind: 'pdf',
    name: 'contract.pdf',
    originalPath: '/Users/alice/contract.pdf',
    byteSize: 1,
    pageCount: 1,
};

async function exportOnce(mergePDFs: () => Promise<MergeResult>) {
    const recorded: unknown[] = [];
    const errors: unknown[] = [];
    const outcomes: MergeResult[] = [];
    await runMergeExport({
        files: [CONTRACT],
        finalPages: [{ id: 'source-1:1', fileId: 'source-1', kind: 'pdf', pageNum: 1 }],
        editsByFile: {},
        notifications: {
            isBusy: false,
            beginMerge: () => true,
            completeMerge: () => undefined,
            finishMerge: () => undefined,
            showExportCompleted: (outcome: MergeResult) => {
                outcomes.push(outcome);
            },
            showError: (error: unknown) => {
                errors.push(error);
            },
        } as unknown as MergeNotificationsApi,
        optimize: {
            imageFit: 'fit',
            optimizationPreset: 'light',
            optimizeOptions: { preset: 'light' },
        },
        mergePort: { savePDFDialog: async () => '/out/merged.pdf', mergePDFs },
        record: (entry) => {
            recorded.push(entry);
        },
        t: (key) => key,
    });
    return { recorded, errors, outcomes };
}

describe('an export of Create a PDF', () => {
    test('names the original it could not read on screen, and never in the bug report', async () => {
        const { recorded, errors, outcomes } = await exportOnce(() =>
            Promise.reject({
                code: 'source_unreadable',
                message: 'source_unreadable',
                meta: { fileId: 'source-1' },
            }),
        );

        assert.deepEqual(errors, [
            {
                code: 'source_unreadable',
                message: 'source_unreadable',
                meta: { fileId: 'source-1', name: 'contract.pdf' },
            },
        ]);
        assert.deepEqual(outcomes, []);
        assert.deepEqual(recorded.at(-1), {
            category: 'export',
            severity: 'error',
            message: 'PDF export failed: source_unreadable',
        });
        assert.ok(!JSON.stringify(recorded).includes('contract'));
    });

    test('passes on what the backend says about the new PDF', async () => {
        const outcome = { optimizationFailedCount: 2, hasSignedSources: true };
        const { recorded, outcomes } = await exportOnce(async () => outcome);

        assert.deepEqual(outcomes, [outcome]);
        assert.deepEqual(recorded.at(-1), {
            category: 'export',
            severity: 'warn',
            message: 'PDF export completed with optimization warnings',
            metadata: outcome,
        });
    });
});
