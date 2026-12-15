import type { JpegQualityValue } from '@/capabilities/compression-profiles';
import { type BasicOptimizationPreset, presetTakesJpegQuality } from '@/modules/merge/model';
import { useTranslation } from '@/shared/i18n';
import { buildJpegQualityOptions, buildPresetSelectOptions } from './output-panel.options';
import { SelectControl } from './SelectControl';
import { JpegTooltip, OptimizationTooltip } from './Tooltips';

interface Props {
    optimizationPreset: BasicOptimizationPreset;
    jpegQuality: JpegQualityValue;
    onJpegQualityChange: (v: JpegQualityValue) => void;
    onOptimizationPresetChange: (v: BasicOptimizationPreset) => void;
}

export function OptimizationSection({
    optimizationPreset,
    jpegQuality,
    onJpegQualityChange,
    onOptimizationPresetChange,
}: Props) {
    const { t } = useTranslation();

    return (
        <div className="output-panel-group output-panel-optimization">
            <SelectControl
                label={t('outputPanel.optimization')}
                helpContent={<OptimizationTooltip />}
                helpAlign="start"
                options={buildPresetSelectOptions(t)}
                value={optimizationPreset}
                onChange={onOptimizationPresetChange}
            />
            <SelectControl
                label={t('compression.jpegQuality.label')}
                helpContent={<JpegTooltip />}
                helpAlign="end"
                className="output-panel-group-fill"
                options={buildJpegQualityOptions(t)}
                value={`${jpegQuality}`}
                disabled={!presetTakesJpegQuality(optimizationPreset)}
                onChange={(value) => onJpegQualityChange(Number(value) as JpegQualityValue)}
            />
        </div>
    );
}
