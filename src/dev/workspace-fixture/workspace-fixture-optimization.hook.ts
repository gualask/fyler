import { useMemo, useState } from 'react';
import { DEFAULT_JPEG_QUALITY, type JpegQualityValue } from '@/capabilities/compression-profiles';
import type { BasicOptimizationPreset, ImageFit } from '@/modules/merge/model';
import { DEFAULT_OPTIMIZATION_PRESET } from '@/modules/merge/model';
import type { OptimizeState } from '@/modules/merge/ui/workspace/main-app.types';

export function useWorkspaceFixtureOptimization(): OptimizeState {
    const [imageFit, setImageFit] = useState<ImageFit>('contain');
    const [jpegQuality, setJpegQuality] = useState<JpegQualityValue>(DEFAULT_JPEG_QUALITY);
    const [optimizationPreset, setOptimizationPreset] = useState<BasicOptimizationPreset>(
        DEFAULT_OPTIMIZATION_PRESET,
    );

    return useMemo(
        () => ({
            imageFit,
            jpegQuality,
            optimizationPreset,
            setImageFit,
            setJpegQuality,
            setOptimizationPreset,
        }),
        [imageFit, jpegQuality, optimizationPreset],
    );
}
