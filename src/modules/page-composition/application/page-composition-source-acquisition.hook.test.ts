import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import type { OpenFilesResult, SourceFile } from '@/capabilities/document-sources';
import type { DocumentSourcesPort } from '@/capabilities/document-sources/source.port';
import type { PageCompositionAction } from '../model';
import { importIntoRegion } from './page-composition-source-acquisition.hook';

type Recorded = { category: string; severity: string; message: string; metadata?: unknown };

const IMAGE: SourceFile = {
    id: 'front',
    kind: 'image',
    name: 'front.png',
    originalPath: '/tmp/front.png',
    byteSize: 1,
    pageCount: 1,
};

const PDF: SourceFile = { ...IMAGE, id: 'document', kind: 'pdf', name: 'document.pdf' };

function result(overrides: Partial<OpenFilesResult>): OpenFilesResult {
    return { files: [], passwordRequired: [], skippedErrors: [], ...overrides };
}

async function importOnce(
    openFiles: () => Promise<OpenFilesResult>,
    { accepted = true }: { accepted?: boolean } = {},
) {
    const recorded: Recorded[] = [];
    const shown: unknown[] = [];
    const committed: PageCompositionAction[] = [];
    const calls = { finished: 0, pageRequests: 0, passwordRequests: 0 };
    await importIntoRegion(
        {
            notifications: {
                isBusy: false,
                beginOpeningFiles: () => accepted,
                finishOpeningFiles: () => {
                    calls.finished += 1;
                },
                beginPageComposition: () => true,
                completePageComposition: () => undefined,
                finishPageComposition: () => undefined,
                showExportCompleted: () => undefined,
                showError: (error) => {
                    shown.push(error);
                },
            },
            documentSources: {
                discardPendingSources: async () => undefined,
            } as unknown as DocumentSourcesPort,
            commit: (action) => {
                committed.push(action);
            },
            releaseFiles: () => undefined,
            focusRegion: () => undefined,
            record: (entry) => {
                recorded.push(entry);
            },
        },
        {
            requestPage: () => {
                calls.pageRequests += 1;
            },
            requestPassword: () => {
                calls.passwordRequests += 1;
            },
        },
        'top',
        openFiles,
    );
    return { recorded, shown, committed, calls };
}

describe('choosing a source for a region leaves a trace for a support report', () => {
    test('an image given to a region is recorded with its region and kind', async () => {
        const { recorded, committed } = await importOnce(async () => result({ files: [IMAGE] }));

        assert.equal(committed.length, 1);
        assert.deepEqual(recorded, [
            {
                category: 'files',
                severity: 'info',
                message: 'Page composition source added',
                metadata: { region: 'top', kind: 'image' },
            },
        ]);
    });

    test('an import that fails records its cause, without the path, and still shows the error', async () => {
        const failure = new Error("Failed to open '/Users/alice/Private Documents/id.png'");
        const { recorded, shown, calls } = await importOnce(() => Promise.reject(failure));

        assert.deepEqual(recorded, [
            {
                category: 'files',
                severity: 'error',
                message: "Page composition source import failed: Failed to open '<path>'",
            },
        ]);
        assert.deepEqual(shown, [failure]);
        assert.equal(calls.finished, 1);
    });

    test('a PDF is not recorded as added until one of its pages is chosen', async () => {
        const { recorded, calls } = await importOnce(async () => result({ files: [PDF] }));

        assert.equal(calls.pageRequests, 1);
        assert.deepEqual(recorded, []);
    });

    test('an import the user gives up on records nothing', async () => {
        const { recorded } = await importOnce(async () => result({}));

        assert.deepEqual(recorded, []);
    });

    test('an import refused while another is running records nothing', async () => {
        const { recorded, calls } = await importOnce(async () => result({ files: [IMAGE] }), {
            accepted: false,
        });

        assert.deepEqual(recorded, []);
        assert.equal(calls.finished, 0);
    });
});
