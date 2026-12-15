import type { PDFDocumentProxy } from 'pdfjs-dist';
import { getDocument } from 'pdfjs-dist/legacy/build/pdf.mjs';
import { vi } from 'vitest';

/** How PDF.js was asked to draw a page: the clockwise degrees and the size in pixels. */
export type DrawnPage = { rotation: number; width: number; height: number };

/**
 * Loads a one-page PDF of 200 x 100 points through the PDF.js build for Node.
 *
 * `pageEntries` joins the page dictionary as written, for example `/Rotate 90`.
 */
export async function loadOnePagePdf(pageEntries = ''): Promise<PDFDocumentProxy> {
    const objects = [
        '<</Type/Catalog/Pages 2 0 R>>',
        '<</Type/Pages/Kids[3 0 R]/Count 1>>',
        `<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]${pageEntries}>>`,
    ];
    let body = '%PDF-1.4\n';
    const offsets = objects.map((object, index) => {
        const offset = body.length;
        body += `${index + 1} 0 obj\n${object}\nendobj\n`;
        return offset;
    });
    const entries = offsets.map((offset) => `${String(offset).padStart(10, '0')} 00000 n \n`);
    const crossReference = `xref\n0 4\n0000000000 65535 f \n${entries.join('')}`;
    const trailer = `trailer<</Size 4/Root 1 0 R>>\nstartxref\n${body.length}\n%%EOF`;
    const data = new TextEncoder().encode(`${body}${crossReference}${trailer}`);
    return getDocument({ data }).promise;
}

function blankCanvas() {
    return {
        width: 0,
        height: 0,
        getContext: () => ({ fillStyle: '', fillRect: () => {} }),
        toBlob: (done: (blob: Blob) => void) => done(new Blob(['jpeg'])),
    };
}

/**
 * Stands in for the canvas and for PDF.js painting, which Node lacks, and records how the first
 * page of `pdfDocument` is asked to be drawn from now on.
 *
 * The caller undoes the canvas stand-in with `vi.unstubAllGlobals()`.
 */
export async function recordDrawnPages(pdfDocument: PDFDocumentProxy): Promise<DrawnPage[]> {
    const drawn: DrawnPage[] = [];
    const page = await pdfDocument.getPage(1);
    vi.spyOn(page, 'render').mockImplementation(({ viewport }) => {
        drawn.push({
            rotation: viewport.rotation,
            width: viewport.width,
            height: viewport.height,
        });
        return { promise: Promise.resolve() } as ReturnType<typeof page.render>;
    });
    vi.stubGlobal('document', { createElement: blankCanvas });
    return drawn;
}
