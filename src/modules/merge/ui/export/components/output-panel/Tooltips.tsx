import {
    JPEG_QUALITY_DESCRIPTIONS,
    JPEG_QUALITY_LABELS,
    JPEG_QUALITY_VALUES,
} from '@/capabilities/compression-profiles';
import type { ImageFit } from '@/modules/merge/model';
import { OPTIMIZATION_PRESETS } from '@/modules/merge/model';
import { useTranslation } from '@/shared/i18n';
import { InfoTooltipContent } from '@/shared/ui/feedback/tooltip';

import { OPTIMIZATION_PRESET_TRANSLATION_KEYS } from './output-panel.options';

export function FitPreview({ mode }: { mode: ImageFit }) {
    return (
        <span className={`fit-preview fit-preview-${mode}`} aria-hidden="true">
            <span className="fit-preview-overflow" />
            <span className="fit-preview-page">
                <span className="fit-preview-media" />
            </span>
        </span>
    );
}

export function OptimizationTooltip() {
    const { t } = useTranslation();

    return (
        <InfoTooltipContent
            title={t('tooltips.optimizationTitle')}
            items={OPTIMIZATION_PRESETS.map((value) => ({
                title: t(OPTIMIZATION_PRESET_TRANSLATION_KEYS[value].label),
                description: t(OPTIMIZATION_PRESET_TRANSLATION_KEYS[value].description),
            }))}
        />
    );
}

export function JpegTooltip() {
    const { t } = useTranslation();

    return (
        <InfoTooltipContent
            title={t('compression.jpegQuality.tooltipTitle')}
            items={JPEG_QUALITY_VALUES.map((quality) => ({
                title: t(JPEG_QUALITY_LABELS[quality], { quality }),
                description: t(JPEG_QUALITY_DESCRIPTIONS[quality]),
            }))}
        />
    );
}
