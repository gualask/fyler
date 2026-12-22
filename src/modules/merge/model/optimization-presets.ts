import {
    BASIC_COMPRESSION_PRESETS,
    explicitJpegQuality,
    type JpegQualityValue,
} from '@/capabilities/compression-profiles';
import type { OptimizeOptions } from './merge.types';
import type { BasicOptimizationPreset } from './optimization.types';

/**
 * The most careful of the presets that reduce images: whoever joins documents did not ask for
 * smaller ones. Batch compression, whose purpose is the size, starts from `balanced`.
 */
export const DEFAULT_OPTIMIZATION_PRESET = 'light' as const;
export const OPTIMIZATION_PRESETS = BASIC_COMPRESSION_PRESETS;

/** `original` re-encodes nothing, so with it a JPEG quality has nothing to decide. */
export function presetTakesJpegQuality(preset: BasicOptimizationPreset): boolean {
    return preset !== 'original';
}

/** What an export asks for: the preset, and the JPEG quality when one was chosen for it. */
export function toOptimizeOptions(
    preset: BasicOptimizationPreset,
    jpegQuality: JpegQualityValue,
): OptimizeOptions {
    return {
        preset,
        jpegQuality: presetTakesJpegQuality(preset) ? explicitJpegQuality(jpegQuality) : undefined,
    };
}
