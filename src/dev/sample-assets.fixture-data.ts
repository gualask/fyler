import type { SourceFile } from '@/capabilities/document-sources';
import type { FileEdits, FinalPage } from '@/modules/merge/model';
import { toFinalPageId } from '@/modules/merge/model';
import landscapeUrl from './assets/landscape.jpg';
import sampleDocumentUrl from './assets/sample-document.pdf';

export const SAMPLE_PDF_FILE: SourceFile = {
    id: 'sample-pdf-file',
    originalPath: sampleDocumentUrl,
    name: 'sample-document.pdf',
    byteSize: 469_513,
    pageCount: 5,
    kind: 'pdf',
};

export const SAMPLE_IMAGE_FILE: SourceFile = {
    id: 'sample-image-file',
    originalPath: landscapeUrl,
    name: 'landscape.jpg',
    byteSize: 101_507,
    pageCount: 1,
    kind: 'image',
};

export function createSampleFixtureFiles(): SourceFile[] {
    return [SAMPLE_PDF_FILE, SAMPLE_IMAGE_FILE].map((file) => ({ ...file }));
}

export function createSampleFinalPages(): FinalPage[] {
    return [
        {
            id: toFinalPageId(SAMPLE_PDF_FILE.id, { kind: 'pdf', pageNum: 1 }),
            fileId: SAMPLE_PDF_FILE.id,
            kind: 'pdf',
            pageNum: 1,
        },
        {
            id: toFinalPageId(SAMPLE_IMAGE_FILE.id, { kind: 'image' }),
            fileId: SAMPLE_IMAGE_FILE.id,
            kind: 'image',
        },
        {
            id: toFinalPageId(SAMPLE_PDF_FILE.id, { kind: 'pdf', pageNum: 3 }),
            fileId: SAMPLE_PDF_FILE.id,
            kind: 'pdf',
            pageNum: 3,
        },
        {
            id: toFinalPageId(SAMPLE_PDF_FILE.id, { kind: 'pdf', pageNum: 5 }),
            fileId: SAMPLE_PDF_FILE.id,
            kind: 'pdf',
            pageNum: 5,
        },
    ];
}

export function createSampleEditsByFile(): Record<string, FileEdits> {
    return {
        [SAMPLE_PDF_FILE.id]: {
            revision: 2,
            pageRotations: {
                3: 1,
                5: 2,
            },
            imageRotation: 0,
        },
        [SAMPLE_IMAGE_FILE.id]: {
            revision: 1,
            pageRotations: {},
            imageRotation: 1,
        },
    };
}
