import { describe, expect, it } from 'vitest';
import type { SourceFile } from '@/capabilities/document-sources';
import {
    canExportComposition,
    EMPTY_PAGE_COMPOSITION,
    ownedSourceIds,
    pageCompositionReducer,
    releasedSourceIds,
    toExportRequest,
} from './page-composition.model';

function file(id: string, kind: SourceFile['kind'] = 'image'): SourceFile {
    return { id, kind, name: id, originalPath: `/tmp/${id}`, byteSize: 1, pageCount: 1 };
}

describe('page composition model', () => {
    it('assigns, rotates, swaps, and removes complete region values', () => {
        const top = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source: { kind: 'image', file: file('front') },
        });
        const rotated = pageCompositionReducer(top, {
            type: 'rotate',
            region: 'top',
            direction: 'ccw',
        });
        expect(rotated.regions.top.rotation).toBe(3);
        const swapped = pageCompositionReducer(rotated, { type: 'swap' });
        expect(swapped.regions.bottom.source?.file.id).toBe('front');
        expect(swapped.regions.bottom.rotation).toBe(3);
        expect(pageCompositionReducer(swapped, { type: 'remove', region: 'bottom' })).toEqual(
            EMPTY_PAGE_COMPOSITION,
        );
    });

    it('retains shared originals while releasing independently generated rasters', () => {
        const pdf = file('document', 'pdf');
        let composition = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source: { kind: 'pdf-page', file: pdf, pageNum: 1, rasterFile: file('raster-1') },
        });
        composition = pageCompositionReducer(composition, {
            type: 'assign',
            region: 'bottom',
            source: { kind: 'pdf-page', file: pdf, pageNum: 2, rasterFile: file('raster-2') },
        });
        const after = pageCompositionReducer(composition, { type: 'remove', region: 'top' });
        expect(releasedSourceIds(composition, after)).toEqual(['raster-1']);
        expect(ownedSourceIds(after)).toEqual(['document', 'raster-2']);
    });

    it('keeps a PDF when another of its pages takes the place of the first', () => {
        const pdf = file('document', 'pdf');
        const before = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source: { kind: 'pdf-page', file: pdf, pageNum: 1, rasterFile: file('raster-1') },
        });
        const after = pageCompositionReducer(before, {
            type: 'assign',
            region: 'top',
            source: { kind: 'pdf-page', file: pdf, pageNum: 3, rasterFile: file('raster-3') },
        });

        expect(releasedSourceIds(before, after)).toEqual(['raster-1']);
    });

    it('keeps an image used on both sides until it leaves both', () => {
        const source = { kind: 'image', file: file('card') } as const;
        const front = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source,
        });
        const both = pageCompositionReducer(front, { type: 'assign', region: 'bottom', source });
        const back = pageCompositionReducer(both, { type: 'remove', region: 'top' });
        const empty = pageCompositionReducer(back, { type: 'remove', region: 'bottom' });

        expect(canExportComposition(both)).toBe(true);
        expect(ownedSourceIds(both)).toEqual(['card']);
        expect(releasedSourceIds(both, back)).toEqual([]);
        expect(releasedSourceIds(back, empty)).toEqual(['card']);
    });

    it('changes orientation without losing sources or rotations', () => {
        let composition = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source: { kind: 'image', file: file('front') },
        });
        composition = pageCompositionReducer(composition, {
            type: 'rotate',
            region: 'top',
            direction: 'cw',
        });

        const horizontal = pageCompositionReducer(composition, {
            type: 'layoutChanged',
            layout: 'a4-side-by-side-halves',
        });

        expect(horizontal.layout).toBe('a4-side-by-side-halves');
        expect(horizontal.regions).toEqual(composition.regions);
    });

    it('exports only a complete composition through raster image references', () => {
        expect(canExportComposition(EMPTY_PAGE_COMPOSITION)).toBe(false);
        const pdf = file('pdf', 'pdf');
        let composition = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source: { kind: 'image', file: file('image') },
        });
        composition = pageCompositionReducer(composition, {
            type: 'assign',
            region: 'bottom',
            source: { kind: 'pdf-page', file: pdf, pageNum: 2, rasterFile: file('raster') },
        });
        composition = pageCompositionReducer(composition, {
            type: 'layoutChanged',
            layout: 'a4-side-by-side-halves',
        });
        const request = toExportRequest(composition, '/tmp/output.jpg', 'jpeg', 'light', 92);
        expect(request.outputFormat).toBe('jpeg');
        expect(request.layout).toBe('a4-side-by-side-halves');
        expect(request.regions).toEqual({
            top: { fileId: 'image', rotation: 0 },
            bottom: { fileId: 'raster', rotation: 0 },
        });
        expect(request.optimization).toEqual({ preset: 'light' });
    });

    it('asks for a JPEG quality only when one other than the default was chosen', () => {
        let composition = pageCompositionReducer(EMPTY_PAGE_COMPOSITION, {
            type: 'assign',
            region: 'top',
            source: { kind: 'image', file: file('front') },
        });
        composition = pageCompositionReducer(composition, {
            type: 'assign',
            region: 'bottom',
            source: { kind: 'image', file: file('back') },
        });

        const automatic = toExportRequest(composition, '/tmp/output.pdf', 'pdf', 'compact', 92);
        const chosen = toExportRequest(composition, '/tmp/output.pdf', 'pdf', 'compact', 85);

        expect(automatic.optimization).toEqual({ preset: 'compact' });
        expect(chosen.optimization).toEqual({ preset: 'compact', jpegQuality: 85 });
    });
});
