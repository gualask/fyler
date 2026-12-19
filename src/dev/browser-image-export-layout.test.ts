import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import { browserImageExportLayout } from './browser-image-export-layout';

describe('browser image export layout', () => {
    test('contain centers the whole image on an A4 page', () => {
        const layout = browserImageExportLayout({ width: 1000, height: 500 }, 'contain', 0);

        assert.deepEqual([layout.pageWidthPt, layout.pageHeightPt], [595, 842]);
        assert.deepEqual([layout.drawWidthPt, layout.drawHeightPt], [595, 297.5]);
        assert.deepEqual([layout.drawXPt, layout.drawYPt], [0, 272.25]);
        assert.equal(layout.clipToPage, false);
    });

    test('a quarter turn swaps the sides before the image is placed', () => {
        assert.deepEqual(
            browserImageExportLayout({ width: 1000, height: 500 }, 'contain', 1),
            browserImageExportLayout({ width: 500, height: 1000 }, 'contain', 0),
        );
    });

    test('cover fills the page and clips what exceeds it', () => {
        const layout = browserImageExportLayout({ width: 1000, height: 500 }, 'cover', 0);

        assert.deepEqual([layout.drawWidthPt, layout.drawHeightPt], [1684, 842]);
        assert.equal(layout.drawXPt, -544.5);
        assert.equal(layout.clipToPage, true);
    });

    test('fit makes the page as large as the image', () => {
        const layout = browserImageExportLayout({ width: 1000, height: 500 }, 'fit', 0);

        assert.deepEqual([layout.pageWidthPt, layout.pageHeightPt], [750, 375]);
        assert.deepEqual([layout.drawWidthPt, layout.drawHeightPt], [750, 375]);
    });
});
