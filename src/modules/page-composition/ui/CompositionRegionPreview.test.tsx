/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { test, vi } from 'vitest';

import type { SourceFile } from '@/capabilities/document-sources';
import type { TranslationKey } from '@/shared/i18n';
import type { InterpolationValues } from '@/shared/i18n/i18n.resources';
import { translate } from '@/shared/i18n/i18n.translate';
import it from '@/shared/i18n/messages/it.json';
import type { CompositionSource } from '../model';
import { CompositionRegionPreview } from './CompositionRegionPreview';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({
        t: (key: TranslationKey, values?: InterpolationValues) => translate(it, key, values),
    }),
}));

vi.mock('@/capabilities/document-preview/image-preview.hook', () => ({
    useImagePreview: () => ({ src: null }),
}));

const RECT = { xPt: 0, yPt: 0, widthPt: 100, heightPt: 100 };

function sourceFile(name: string, kind: SourceFile['kind']): SourceFile {
    return { id: name, originalPath: `/source/${name}`, name, byteSize: 1, pageCount: 1, kind };
}

function regionMarkup(source: CompositionSource): string {
    const region = {
        regionRect: RECT,
        drawRect: RECT,
        rotation: 0,
        clipRect: null,
        effectiveDpi: null,
        qualityWarning: false,
    } as const;
    return renderToStaticMarkup(
        createElement(CompositionRegionPreview, {
            region: 'top',
            composition: {
                layout: 'a4-stacked-halves',
                regions: { top: { source, rotation: 0 }, bottom: { source: null, rotation: 0 } },
            },
            layout: {
                layout: 'a4-stacked-halves',
                pageRect: RECT,
                regions: { top: region, bottom: region },
            },
            buttonRef: { current: null },
            onChoose: () => undefined,
            onRotate: () => undefined,
            onRemove: () => undefined,
            disabled: false,
            isDropTarget: false,
            animateLayout: false,
        }),
    );
}

test('a PDF page is described in the language of the app', () => {
    const markup = regionMarkup({
        kind: 'pdf-page',
        file: sourceFile('patente.pdf', 'pdf'),
        pageNum: 2,
        rasterFile: sourceFile('raster.jpg', 'image'),
    });

    assert.match(markup, /aria-label="[^"]*patente\.pdf, pagina 2"/);
    assert.match(markup, /<span class="sr-only">patente\.pdf, pagina 2<\/span>/);
});

test('an image is described by its name alone', () => {
    const markup = regionMarkup({ kind: 'image', file: sourceFile('fronte.jpg', 'image') });

    assert.match(markup, /<span class="sr-only">fronte\.jpg<\/span>/);
});
