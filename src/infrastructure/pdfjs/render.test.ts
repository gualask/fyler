/// <reference types="node" />

import assert from 'node:assert/strict';
import { afterEach, describe, test, vi } from 'vitest';
import { renderPdfPage } from './render';
import { loadOnePagePdf, recordDrawnPages } from './render.test-support';

// The browser build of PDF.js does not load in Node, and rendering needs only its worker setting.
vi.mock('pdfjs-dist', () => ({ GlobalWorkerOptions: {} }));

describe('PDF page rendering', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    test('a page saved turned by a quarter is drawn the way a reader sees it', async () => {
        const pdf = await loadOnePagePdf('/Rotate 90');
        const drawn = await recordDrawnPages(pdf);

        const { aspectRatio } = await renderPdfPage(pdf, 1, 100, 0.9);

        assert.equal(aspectRatio, 0.5);
        assert.deepEqual(drawn, [{ rotation: 90, width: 100, height: 200 }]);
    });

    test('the turns asked for are added to the ones the page was saved with', async () => {
        const cases = [
            { saved: 90, asked: 90, drawn: { rotation: 180, width: 100, height: 50 } },
            { saved: 270, asked: 180, drawn: { rotation: 90, width: 100, height: 200 } },
            { saved: 270, asked: 90, drawn: { rotation: 0, width: 100, height: 50 } },
        ];

        for (const { saved, asked, drawn: expected } of cases) {
            const pdf = await loadOnePagePdf(`/Rotate ${saved}`);
            const drawn = await recordDrawnPages(pdf);

            const { aspectRatio } = await renderPdfPage(pdf, 1, 100, 0.9, asked);

            assert.deepEqual(drawn, [expected], `saved ${saved}, asked ${asked}`);
            assert.equal(aspectRatio, expected.width / expected.height);
        }
    });

    test('a page saved without a rotation is drawn with the turns asked for alone', async () => {
        const pdf = await loadOnePagePdf();
        const drawn = await recordDrawnPages(pdf);

        const { aspectRatio } = await renderPdfPage(pdf, 1, 100, 0.9, 270);

        assert.equal(aspectRatio, 0.5);
        assert.deepEqual(drawn, [{ rotation: 270, width: 100, height: 200 }]);
    });
});
