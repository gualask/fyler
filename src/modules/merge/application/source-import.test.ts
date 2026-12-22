import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import type { OpenFilesResult } from '@/capabilities/document-sources';
import { type AddFiles, DROPPED_FILES, importSources, PICKED_FILES } from './source-import';

type Recorded = { category: string; severity: string; message: string; metadata?: unknown };

const RESULT: OpenFilesResult = {
    files: [
        {
            id: 'scan',
            kind: 'pdf',
            name: 'scan.pdf',
            originalPath: '/tmp/scan.pdf',
            byteSize: 1,
            pageCount: 1,
        },
    ],
    passwordRequired: [],
    skippedErrors: [],
    alreadyOpen: [],
};

function setup({ accepted = true }: { accepted?: boolean } = {}) {
    const recorded: Recorded[] = [];
    const shown: unknown[] = [];
    const calls = { opened: 0, finished: 0 };
    const addFiles: AddFiles = async (openFiles, { onImportReady }) => {
        const { files, skippedErrors } = await openFiles();
        onImportReady();
        return { files, skippedErrors };
    };
    return {
        recorded,
        shown,
        calls,
        request: {
            addFiles,
            openFiles: async () => {
                calls.opened += 1;
                return RESULT;
            },
            notifications: {
                beginOpeningFiles: () => accepted,
                finishOpeningFiles: () => {
                    calls.finished += 1;
                },
                showError: (error: unknown) => {
                    shown.push(error);
                },
            },
            record: (entry: Recorded) => {
                recorded.push(entry);
            },
        },
    };
}

describe('picked and dropped files leave the same trace', () => {
    test.each([
        { name: 'picked', origin: PICKED_FILES },
        { name: 'dropped', origin: DROPPED_FILES },
    ])('$name files record their start and what was added', async ({ origin }) => {
        const { request, recorded } = setup();

        await importSources({ ...request, origin });

        assert.deepEqual(recorded, [
            { category: 'files', severity: 'info', message: origin.startedMessage },
            {
                category: 'files',
                severity: 'info',
                message: 'Files added to workspace',
                metadata: { addedCount: 1, skippedCount: 0 },
            },
        ]);
    });

    test('a drop that fails records its cause, without the path, and still shows it', async () => {
        const { request, recorded, shown, calls } = setup();
        const failure = new Error("Failed to open '/Users/alice/Private Documents/scan.pdf'");

        await importSources({
            ...request,
            origin: DROPPED_FILES,
            openFiles: () => Promise.reject(failure),
        });

        assert.deepEqual(recorded.at(-1), {
            category: 'files',
            severity: 'error',
            message: "Open files failed: Failed to open '<path>'",
        });
        assert.deepEqual(shown, [failure]);
        assert.equal(calls.finished, 1);
    });
});

test('nothing opens while another operation owns the window', async () => {
    const { request, recorded, calls } = setup({ accepted: false });

    await importSources({ ...request, origin: DROPPED_FILES });

    assert.equal(calls.opened, 0);
    assert.deepEqual(recorded, []);
});
