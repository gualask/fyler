import assert from 'node:assert/strict';
import { test } from 'vitest';

import { withSourceName } from './app-error';

const FILES = [
    { id: 'source-1', name: 'contract.pdf' },
    { id: 'source-2', name: 'photo.png' },
];

test('a failure about a source gets the name of its file', () => {
    assert.deepEqual(
        withSourceName({ code: 'source_unreadable', meta: { fileId: 'source-2' } }, FILES),
        {
            code: 'source_unreadable',
            message: undefined,
            meta: { fileId: 'source-2', name: 'photo.png' },
        },
    );
});

test('any other failure stays as it is', () => {
    for (const error of [
        new Error('disk full'),
        { code: 'no_documents_to_merge' },
        { code: 'source_unreadable', meta: { fileId: 'unknown' } },
    ]) {
        assert.equal(withSourceName(error, FILES), error);
    }
});
