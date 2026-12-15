/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { test, vi } from 'vitest';
import type { DiagnosticsSnapshot } from '@/shared/diagnostics';
import { SupportReportSections } from './ReportSections';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({
        t: (key: string) => key,
    }),
}));

function render(workflow: DiagnosticsSnapshot['session']['workflow']): string {
    const snapshot: DiagnosticsSnapshot = {
        generatedAt: '2026-12-15T09:00:00.000Z',
        app: {
            appName: 'Fyler',
            version: '2.0.0',
            identifier: 'io.github.gualask.fyler',
            platform: 'macos',
            arch: 'aarch64',
        },
        preferences: { locale: 'it', theme: 'dark' },
        session: { alwaysOnTop: false, workflow },
        recentEvents: [],
    };
    return renderToStaticMarkup(
        createElement(SupportReportSections, { snapshot, recentEvents: [] }),
    );
}

/** The value shown next to a label. */
function shownValue(markup: string, label: string): string | undefined {
    const row = markup.match(
        new RegExp(`<dt[^>]*>${label.replace(/\./g, '\\.')}</dt><dd[^>]*>([^<]*)</dd>`),
    );
    return row?.[1];
}

test('the home screen shows no task and no output settings', () => {
    const markup = render(null);

    assert.equal(shownValue(markup, 'support.dialog.task'), 'support.dialog.noTask');
    assert.doesNotMatch(markup, /support\.dialog\.outputSettings/);
    assert.doesNotMatch(markup, /support\.dialog\.fileCount/);
});

test('a merge session shows its own rows', () => {
    const markup = render({
        workflow: 'merge',
        fileCount: 4,
        finalPageCount: 8,
        optimizationPreset: 'original',
        imageFit: 'contain',
    });

    assert.equal(shownValue(markup, 'support.dialog.task'), 'taskHome.merge.title');
    assert.equal(shownValue(markup, 'support.dialog.fileCount'), '4');
    assert.equal(shownValue(markup, 'support.dialog.finalPageCount'), '8');
    assert.equal(shownValue(markup, 'support.dialog.imageFit'), 'contain');
    assert.equal(shownValue(markup, 'support.dialog.jpegQuality'), 'support.auto');
    assert.doesNotMatch(markup, /support\.dialog\.layout/);
});

test('a front/back session shows its sides in place of file counts', () => {
    const markup = render({
        workflow: 'page-composition',
        front: 'image',
        back: null,
        layout: 'a4-side-by-side-halves',
        outputFormat: 'pdf',
        optimizationPreset: 'light',
        jpegQuality: 92,
    });

    assert.equal(shownValue(markup, 'support.dialog.task'), 'taskHome.composition.title');
    assert.equal(shownValue(markup, 'support.dialog.frontSide'), 'image');
    assert.equal(shownValue(markup, 'support.dialog.backSide'), 'support.dialog.sideEmpty');
    assert.equal(shownValue(markup, 'support.dialog.layout'), 'a4-side-by-side-halves');
    assert.equal(shownValue(markup, 'support.dialog.outputFormat'), 'pdf');
    assert.doesNotMatch(markup, /support\.dialog\.fileCount/);
    assert.doesNotMatch(markup, /support\.dialog\.imageFit/);
});

test('a batch session shows whether a destination is set, not where it is', () => {
    const markup = render({
        workflow: 'batch-compression',
        fileCount: 3,
        optimizationPreset: 'balanced',
        imageOutput: 'convertToJpeg',
        jpegQuality: 90,
        hasDestination: false,
    });

    assert.equal(shownValue(markup, 'support.dialog.task'), 'taskHome.compression.title');
    assert.equal(shownValue(markup, 'support.dialog.fileCount'), '3');
    assert.equal(
        shownValue(markup, 'support.dialog.destination'),
        'support.dialog.destinationNotSet',
    );
    assert.equal(shownValue(markup, 'support.dialog.imageFormat'), 'convertToJpeg');
    assert.equal(shownValue(markup, 'support.dialog.jpegQuality'), '90');
    assert.doesNotMatch(markup, /support\.dialog\.finalPageCount/);
});
