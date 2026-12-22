import type {
    BatchImageFormat,
    BatchRefusal,
    BatchSource,
    PickedBatchSource,
} from './batch-compression.types';

const PDF_EXTENSION = 'pdf';
/** The format an image's name claims: it stands in until the backend reports the real one. */
const IMAGE_FORMAT_BY_EXTENSION: Readonly<Record<string, BatchImageFormat>> = {
    jpg: 'jpeg',
    jpeg: 'jpeg',
    png: 'png',
    webp: 'webP',
    bmp: 'bmp',
};
export const BATCH_IMAGE_PREVIEW_LONG_SIDE = 96;

function extensionFromName(name: string): string {
    const index = name.lastIndexOf('.');
    return index > 0 ? name.slice(index + 1).toLowerCase() : '';
}

/** The files that cannot be shown either: the others still have a picture to recognize them by. */
const REFUSALS_WITHOUT_PREVIEW: ReadonlySet<BatchRefusal> = new Set([
    'unsupportedFormat',
    'protectedPdf',
    'sourceUnreadable',
    'sourceTooLarge',
]);

export function hasPreview({ refusal }: BatchSource): boolean {
    return !refusal || !REFUSALS_WITHOUT_PREVIEW.has(refusal);
}

/** Lists the picked files that are not there yet. The backend leaves out the foreign types. */
export function createBatchSources(
    picked: PickedBatchSource[],
    existingPaths: ReadonlySet<string>,
    createId: () => string,
): BatchSource[] {
    const paths = new Set(existingPaths);
    const sources: BatchSource[] = [];
    for (const source of picked) {
        if (paths.has(source.path)) continue;
        paths.add(source.path);
        const extension = extensionFromName(source.name);
        sources.push({
            id: createId(),
            path: source.path,
            name: source.name,
            kind: extension === PDF_EXTENSION ? 'pdf' : 'image',
            imageFormat: source.imageFormat ?? IMAGE_FORMAT_BY_EXTENSION[extension],
            pickedOriginalBytes: source.originalBytes,
            originalDimensions: source.originalDimensions,
            pageCount: source.pageCount,
            refusal: source.refusal,
            state: source.refusal ? 'skipped' : 'ready',
        });
    }
    return sources;
}
