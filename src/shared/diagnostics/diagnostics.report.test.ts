import assert from 'node:assert/strict';
import { test } from 'vitest';
import { formatDiagnosticsReport } from './diagnostics.report';
import type { DiagnosticsSnapshot } from './diagnostics.types';

function report(workflow: DiagnosticsSnapshot['session']['workflow']): string {
    return formatDiagnosticsReport({
        generatedAt: '2026-12-15T09:00:00.000Z',
        app: {
            appName: 'Fyler',
            version: '2.0.0',
            identifier: 'io.github.gualask.fyler',
            platform: 'macos',
            arch: 'aarch64',
        },
        preferences: { locale: 'it', theme: 'dark' },
        session: { alwaysOnTop: true, workflow },
        recentEvents: [],
    });
}

/** The lines between the `Session` heading and the blank line that closes the section. */
function sessionLines(text: string): string[] {
    const lines = text.split('\n');
    const start = lines.indexOf('Session') + 1;
    return lines.slice(start, lines.indexOf('', start));
}

test('the home screen reports no task', () => {
    assert.deepEqual(sessionLines(report(null)), ['- Always on top: on', '- Task: none']);
});

test('a merge session reports its files, pages and export settings', () => {
    const lines = sessionLines(
        report({
            workflow: 'merge',
            fileCount: 4,
            finalPageCount: 8,
            optimizationPreset: 'original',
            imageFit: 'contain',
        }),
    );

    assert.deepEqual(lines, [
        '- Always on top: on',
        '- Task: merge',
        '- Files loaded: 4',
        '- Final pages: 8',
        '- Optimization preset: original',
        '- Image fit: contain',
        '- JPEG quality: auto',
    ]);
});

test('a front/back session reports what each side holds and the output settings', () => {
    const lines = sessionLines(
        report({
            workflow: 'page-composition',
            front: 'pdf-page',
            back: null,
            layout: 'a4-stacked-halves',
            outputFormat: 'jpeg',
            optimizationPreset: 'compact',
            jpegQuality: 85,
        }),
    );

    assert.deepEqual(lines, [
        '- Always on top: on',
        '- Task: page-composition',
        '- Front: pdf-page',
        '- Back: empty',
        '- Layout: a4-stacked-halves',
        '- Output format: jpeg',
        '- Optimization preset: compact',
        '- JPEG quality: 85',
    ]);
});

test('a batch session reports its settings and never the destination path', () => {
    const lines = sessionLines(
        report({
            workflow: 'batch-compression',
            fileCount: 3,
            optimizationPreset: 'balanced',
            imageOutput: 'keepSourceFormat',
            jpegQuality: 92,
            hasDestination: true,
        }),
    );

    assert.deepEqual(lines, [
        '- Always on top: on',
        '- Task: batch-compression',
        '- Files loaded: 3',
        '- Optimization preset: balanced',
        '- Image format: keepSourceFormat',
        '- JPEG quality: 92',
        '- Destination: set',
    ]);
});
