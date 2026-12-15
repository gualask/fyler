import { afterEach, describe, expect, it, vi } from 'vitest';
import { loadOnePagePdf, recordDrawnPages } from '@/infrastructure/pdfjs/render.test-support';
import { rasterizePdfPage, requiredPdfRasterSize } from './pdf-page-raster';

// The browser build of PDF.js does not load in Node, and rendering needs only its worker setting.
vi.mock('pdfjs-dist', () => ({ GlobalWorkerOptions: {} }));

describe('PDF page raster resolution', () => {
    it('covers 300 effective DPI for landscape pages under both orientations', () => {
        const size = requiredPdfRasterSize(2);
        expect(size.width).toBeGreaterThanOrEqual(Math.ceil((190 / 25.4) * 300));
        expect(size.height).toBe(Math.ceil(size.width / 2));
    });

    it('covers portrait pages without synthesizing a different aspect ratio', () => {
        const size = requiredPdfRasterSize(0.7);
        expect(size.height).toBe(Math.ceil(size.width / 0.7));
        expect(size.width * size.height).toBeLessThanOrEqual(64 * 1024 * 1024);
    });

    it('rejects invalid page geometry', () => {
        expect(() => requiredPdfRasterSize(0)).toThrow();
        expect(() => requiredPdfRasterSize(Number.NaN)).toThrow();
    });
});

describe('PDF page raster', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('draws a page saved turned by a quarter once, in the proportions a reader sees', async () => {
        const pdf = await loadOnePagePdf('/Rotate 90');
        const drawn = await recordDrawnPages(pdf);

        await rasterizePdfPage(pdf, 1);

        const { width } = requiredPdfRasterSize(0.5);
        expect(drawn).toHaveLength(1);
        expect(drawn[0].rotation).toBe(90);
        expect(drawn[0].width).toBeCloseTo(width);
        expect(drawn[0].height).toBeCloseTo(width * 2);
    });
});
