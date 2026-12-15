import {
    COMPRESSION_PRESET_LABELS,
    JPEG_QUALITY_LABELS,
    JPEG_QUALITY_VALUES,
    type JpegQualityValue,
} from '@/capabilities/compression-profiles';
import type { BasicOptimizationPreset, ImageFit } from '@/modules/merge/model';
import { OPTIMIZATION_PRESETS } from '@/modules/merge/model';
import type { TranslationKey } from '@/shared/i18n';
import type { SelectOption } from './SelectControl';

type PresetTranslationKeys = {
    label: TranslationKey;
    description: TranslationKey;
};

type Translate = (key: TranslationKey, params?: Record<string, string | number>) => string;

const IMAGE_FIT_ORDER: ImageFit[] = ['contain', 'fit', 'cover'];

export const IMAGE_FIT_TRANSLATION_KEYS = {
    contain: 'outputPanel.imageFitOptions.contain',
    fit: 'outputPanel.imageFitOptions.fit',
    cover: 'outputPanel.imageFitOptions.cover',
} as const satisfies Record<ImageFit, TranslationKey>;

export const OPTIMIZATION_PRESET_TRANSLATION_KEYS = {
    original: {
        label: COMPRESSION_PRESET_LABELS.original,
        description: 'outputPanel.presets.original.description',
    },
    light: {
        label: COMPRESSION_PRESET_LABELS.light,
        description: 'outputPanel.presets.light.description',
    },
    balanced: {
        label: COMPRESSION_PRESET_LABELS.balanced,
        description: 'outputPanel.presets.balanced.description',
    },
    compact: {
        label: COMPRESSION_PRESET_LABELS.compact,
        description: 'outputPanel.presets.compact.description',
    },
} as const satisfies Record<BasicOptimizationPreset, PresetTranslationKeys>;

/** Builds translated options for the Image Fit toggle group (stable order). */
export function buildImageFitOptions(t: Translate): SelectOption<ImageFit>[] {
    return IMAGE_FIT_ORDER.map((value) => ({
        value,
        label: t(IMAGE_FIT_TRANSLATION_KEYS[value]),
    }));
}

/** Builds optimization preset options for the preset select. */
export function buildPresetSelectOptions(t: Translate): SelectOption<BasicOptimizationPreset>[] {
    return OPTIMIZATION_PRESETS.map((value) => ({
        value,
        label: t(OPTIMIZATION_PRESET_TRANSLATION_KEYS[value].label),
    }));
}

/** Builds the JPEG quality options, the same ones every workflow offers. */
export function buildJpegQualityOptions(t: Translate): SelectOption<`${JpegQualityValue}`>[] {
    return JPEG_QUALITY_VALUES.map((quality) => ({
        value: `${quality}` as const,
        label: t(JPEG_QUALITY_LABELS[quality], { quality }),
    }));
}
