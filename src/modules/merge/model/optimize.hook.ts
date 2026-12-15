import { useState } from 'react';

import { DEFAULT_JPEG_QUALITY, type JpegQualityValue } from '@/capabilities/compression-profiles';
import type { ImageFit } from './merge.types';
import type { BasicOptimizationPreset } from './optimization.types';
import { DEFAULT_OPTIMIZATION_PRESET, toOptimizeOptions } from './optimization-presets';

export type { ImageFit };

export function useOptimize() {
    const [imageFit, setImageFit] = useState<ImageFit>('contain');
    const [optimizationPreset, setOptimizationPreset] = useState<BasicOptimizationPreset>(
        DEFAULT_OPTIMIZATION_PRESET,
    );
    const [jpegQuality, setJpegQuality] = useState<JpegQualityValue>(DEFAULT_JPEG_QUALITY);

    return {
        imageFit,
        jpegQuality,
        optimizationPreset,
        optimizeOptions: toOptimizeOptions(optimizationPreset, jpegQuality),
        setImageFit,
        setJpegQuality,
        setOptimizationPreset,
    };
}
