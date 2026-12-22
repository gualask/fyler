import type { TranslationKey } from '@/shared/i18n';
import type { BasicCompressionPreset } from './compression-profiles';

/**
 * The presets that reduce images, for every workflow but Create a PDF, which alone also offers
 * `original`: it can join files and leave their images as they are. In batch compression that would
 * mean not compressing, and a front/back page is drawn anew and has to stay easy to send.
 */
export type CompressionPresetValue = Exclude<BasicCompressionPreset, 'original'>;
export const COMPRESSION_PRESET_VALUES = [
    'light',
    'balanced',
    'compact',
] as const satisfies readonly CompressionPresetValue[];

export const JPEG_QUALITY_VALUES = [95, 92, 90, 85] as const;
export type JpegQualityValue = (typeof JPEG_QUALITY_VALUES)[number];

/** The quality every workflow starts from: the one automatic compression uses. */
export const DEFAULT_JPEG_QUALITY = 92 satisfies JpegQualityValue;

/**
 * The quality to ask for when pages are exported: none for the default one. That leaves the
 * compression automatic, so an image that needs no change stays as it is.
 *
 * Batch compression does not use this and always sends its quality: a JPEG saved at a very high one
 * gets much smaller at the default, even at the size it already has, and one that does not is kept.
 */
export function explicitJpegQuality(quality: JpegQualityValue): JpegQualityValue | undefined {
    return quality === DEFAULT_JPEG_QUALITY ? undefined : quality;
}

export const COMPRESSION_PRESET_LABELS = {
    original: 'compression.presets.original',
    light: 'compression.presets.light',
    balanced: 'compression.presets.balanced',
    compact: 'compression.presets.compact',
} as const satisfies Record<BasicCompressionPreset, TranslationKey>;

export const JPEG_QUALITY_LABELS = {
    95: 'compression.jpegQuality.maximum',
    92: 'compression.jpegQuality.high',
    90: 'compression.jpegQuality.medium',
    85: 'compression.jpegQuality.low',
} as const satisfies Record<JpegQualityValue, TranslationKey>;

export const JPEG_QUALITY_DESCRIPTIONS = {
    95: 'compression.jpegQuality.maximumDescription',
    92: 'compression.jpegQuality.highDescription',
    90: 'compression.jpegQuality.mediumDescription',
    85: 'compression.jpegQuality.lowDescription',
} as const satisfies Record<JpegQualityValue, TranslationKey>;
