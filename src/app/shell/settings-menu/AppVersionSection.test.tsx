/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { test, vi } from 'vitest';
import type { UpdateCheckStatus, UpdateControl } from '@/app/updates';
import { AppVersionSection } from './AppVersionSection';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, values?: Record<string, string>) =>
            values ? `${key}:${Object.values(values).join()}` : key,
    }),
}));

function render(updates: UpdateControl) {
    return renderToStaticMarkup(createElement(AppVersionSection, { appVersion: '2.1.0', updates }));
}

function renderCheck(status: UpdateCheckStatus) {
    return render({
        kind: 'check',
        status,
        availableVersion: '2.2.0',
        onCheck: () => undefined,
    });
}

test('shows the running version next to the outcome of the last check', () => {
    const outcomes: Record<UpdateCheckStatus, RegExp> = {
        checking: /role="status">update\.checking</,
        'up-to-date': /role="status">update\.upToDate</,
        available: /role="status">update\.versionAvailable:2\.2\.0</,
        failed: /role="status">update\.checkFailed</,
    };

    for (const [status, outcome] of Object.entries(outcomes)) {
        const markup = renderCheck(status as UpdateCheckStatus);
        assert.match(markup, /Fyler 2\.1\.0/);
        assert.match(markup, outcome);
    }
});

test('a build without the updater offers the download instead of a check', () => {
    const markup = render({ kind: 'download', onDownload: () => undefined });

    assert.match(markup, /Fyler 2\.1\.0/);
    assert.match(markup, /update\.downloadLatest/);
    assert.doesNotMatch(markup, /update\.check/);
    assert.doesNotMatch(markup, /role="status"/);
});
