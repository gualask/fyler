import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import type { OpenFilesResult, SourceFile } from '@/capabilities/document-sources';
import type { DocumentSourcesPort } from '@/capabilities/document-sources/source.port';
import {
    type CompositionSource,
    EMPTY_PAGE_COMPOSITION,
    type PageComposition,
    type PageCompositionAction,
    pageCompositionReducer,
} from '../model';
import { dropIntoRegion, importIntoRegion } from './page-composition-source-acquisition.hook';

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
    return { files: [], passwordRequired: [], skippedErrors: [], alreadyOpen: [], ...overrides };
}

function setup({
    accepted = true,
    composition = EMPTY_PAGE_COMPOSITION,
    openDropped = async () => result({}),
}: {
    accepted?: boolean;
    composition?: PageComposition;
    openDropped?: (paths: string[]) => Promise<OpenFilesResult>;
} = {}) {
    const recorded: Recorded[] = [];
    const shown: unknown[] = [];
    const toasts: string[] = [];
    const committed: PageCompositionAction[] = [];
    const pageRequests: { region: string; file: SourceFile }[] = [];
    const calls = { finished: 0, passwordRequests: 0 };
    const context: Parameters<typeof importIntoRegion>[0] = {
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
            showToast: (_tone, message) => {
                toasts.push(message);
            },
        },
        compositionRef: { current: composition },
        documentSources: { openFilesFromPaths: openDropped } as unknown as DocumentSourcesPort,
        commit: (action) => {
            committed.push(action);
        },
        focusRegion: () => undefined,
        record: (entry) => {
            recorded.push(entry);
        },
    };
    const resolution: Parameters<typeof importIntoRegion>[1] = {
        requestPage: (request) => {
            if (request && typeof request !== 'function') pageRequests.push(request);
        },
        requestPassword: () => {
            calls.passwordRequests += 1;
        },
    };
    return { context, resolution, recorded, shown, toasts, committed, pageRequests, calls };
}

async function importOnce(
    openFiles: () => Promise<OpenFilesResult>,
    options: Parameters<typeof setup>[0] = {},
) {
    const { context, resolution, ...seen } = setup(options);
    await importIntoRegion(context, resolution, 'top', openFiles);
    return seen;
}

function withBackSide(source: CompositionSource): PageComposition {
    return pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
        type: 'assign',
        region: 'bottom',
        source,
    });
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
        const { recorded, pageRequests } = await importOnce(async () => result({ files: [PDF] }));

        assert.deepEqual(pageRequests, [{ region: 'top', file: PDF }]);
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

describe('a file that is already on the other side can be chosen again', () => {
    test('a PDF opens its pages again, without asking for its password', async () => {
        const composition = withBackSide({
            kind: 'pdf-page',
            file: PDF,
            pageNum: 1,
            rasterFile: { ...IMAGE, id: 'raster' },
        });
        const { pageRequests, calls, committed } = await importOnce(
            async () => result({ alreadyOpen: [PDF.id] }),
            { composition },
        );

        assert.deepEqual(pageRequests, [{ region: 'top', file: PDF }]);
        assert.equal(calls.passwordRequests, 0);
        assert.deepEqual(committed, []);
    });

    test('an image goes on this side too', async () => {
        const { committed } = await importOnce(async () => result({ alreadyOpen: [IMAGE.id] }), {
            composition: withBackSide({ kind: 'image', file: IMAGE }),
        });

        assert.deepEqual(committed, [
            { type: 'assign', region: 'top', source: { kind: 'image', file: IMAGE } },
        ]);
    });
});

describe('a side takes one dropped file', () => {
    test('one file is loaded', async () => {
        const opened: string[][] = [];
        const { context, resolution, committed, toasts } = setup({
            openDropped: async (paths) => {
                opened.push(paths);
                return result({ files: [IMAGE] });
            },
        });

        await dropIntoRegion(context, resolution, 'top', ['/tmp/front.png'], 'One file');

        assert.deepEqual(opened, [['/tmp/front.png']]);
        assert.equal(committed.length, 1);
        assert.deepEqual(toasts, []);
    });

    test('several files load nothing and say why', async () => {
        const { context, resolution, committed, toasts, calls } = setup({
            openDropped: () => Promise.reject(new Error('nothing should be opened')),
        });

        await dropIntoRegion(
            context,
            resolution,
            'top',
            ['/tmp/front.png', '/tmp/back.png'],
            'One file',
        );

        assert.deepEqual(toasts, ['One file']);
        assert.deepEqual(committed, []);
        assert.equal(calls.finished, 0);
    });
});
