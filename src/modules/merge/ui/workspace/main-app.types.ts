import type { JpegQualityValue } from '@/capabilities/compression-profiles';
import type { BasicOptimizationPreset, ImageFit } from '@/modules/merge/model';

export type OptimizeState = {
    imageFit: ImageFit;
    jpegQuality: JpegQualityValue;
    optimizationPreset: BasicOptimizationPreset;
    setImageFit: (v: ImageFit) => void;
    setJpegQuality: (v: JpegQualityValue) => void;
    setOptimizationPreset: (v: BasicOptimizationPreset) => void;
};
