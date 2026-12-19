import type {
    BatchImageFormat,
    BatchSource,
    BatchSourceKind,
    PickedBatchSource,
} from './batch-compression.types';

const PDF_EXTENSIONS = new Set(['pdf']);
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

function sourceKind(extension: string): BatchSourceKind {
    if (PDF_EXTENSIONS.has(extension)) return 'pdf';
    if (Object.hasOwn(IMAGE_FORMAT_BY_EXTENSION, extension)) return 'image';
    return 'unsupported';
}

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
            kind: sourceKind(extension),
            imageFormat: source.imageFormat ?? IMAGE_FORMAT_BY_EXTENSION[extension],
            pickedOriginalBytes: source.originalBytes,
            originalDimensions: source.originalDimensions,
            pageCount: source.pageCount,
            state: 'ready',
        });
    }
    return sources;
}
