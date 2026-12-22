/// <reference types="node" />

import assert from 'node:assert/strict';
import { test } from 'vitest';
import { classifyAddFilesResult } from './add-files-action-result.js';

const classify = (addedCount: number, skippedCount: number) =>
    classifyAddFilesResult({ addedCount, skippedCount, emptyMessage: 'Nothing chosen' });

test('classifies add-files results for diagnostics', () => {
    assert.deepEqual(classify(2, 0), {
        diagnosticSeverity: 'info',
        diagnosticMessage: 'Files added to workspace',
        metadata: { addedCount: 2, skippedCount: 0 },
    });

    assert.deepEqual(classify(0, 0), {
        diagnosticSeverity: 'info',
        diagnosticMessage: 'Nothing chosen',
        metadata: { addedCount: 0, skippedCount: 0 },
    });

    assert.deepEqual(classify(0, 3), {
        diagnosticSeverity: 'warn',
        diagnosticMessage: 'Open files completed with skipped files',
        metadata: { addedCount: 0, skippedCount: 3 },
    });
});
