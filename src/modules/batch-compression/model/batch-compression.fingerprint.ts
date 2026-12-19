import type {
    BatchCompressionSettings,
    BatchFileResult,
    BatchSource,
} from './batch-compression.types';

function outputsJpeg(source: BatchSource, settings: BatchCompressionSettings): boolean {
    return settings.imageOutputMode === 'convertToJpeg' || source.imageFormat === 'jpeg';
}

function backgroundIsRelevant(source: BatchSource, settings: BatchCompressionSettings): boolean {
    return (
        outputsJpeg(source, settings) &&
        (source.imageFormat === 'png' || source.imageFormat === 'webP')
    );
}

function skipFingerprint(result: BatchFileResult | undefined): string | undefined {
    if (result?.status !== 'skipped' || !result.skipReason) return undefined;
    return `skip:${result.skipReason}`;
}

/** Names the settings that decide the output of a source: equal names, equal output. */
export function settingsFingerprint(
    source: BatchSource,
    settings: BatchCompressionSettings,
): string {
    const stableSkip = skipFingerprint(source.result);
    if (stableSkip) return stableSkip;
    if (source.kind === 'unsupported') return 'unsupported';
    if (source.kind === 'pdf') {
        return `pdf|${settings.preset}|q:${settings.jpegQuality}`;
    }

    const parts = [`image|${settings.preset}|mode:${settings.imageOutputMode}`];
    if (outputsJpeg(source, settings)) parts.push(`q:${settings.jpegQuality}`);
    if (backgroundIsRelevant(source, settings)) {
        parts.push(`bg:${settings.jpegBackground.join(',')}`);
    }
    return parts.join('|');
}

export function completedFingerprint(
    source: BatchSource,
    result: BatchFileResult,
    settings: BatchCompressionSettings,
): string {
    if (result.status === 'skipped' && result.skipReason) return `skip:${result.skipReason}`;
    return settingsFingerprint({ ...source, result: undefined }, settings);
}
