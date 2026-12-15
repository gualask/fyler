import { type ReactNode, useId } from 'react';

import { useTranslation } from '@/shared/i18n';
import { InfoTooltip, type TooltipAlign } from '@/shared/ui/feedback/tooltip';

export type SelectOption<T extends string> = {
    value: T;
    label: string;
    disabled?: boolean;
};

export function SelectControl<T extends string>({
    label,
    helpContent,
    helpAlign,
    className,
    options,
    value,
    disabled,
    onChange,
}: {
    label?: string;
    helpContent?: ReactNode;
    helpAlign?: TooltipAlign;
    className?: string;
    options: SelectOption<T>[];
    value: T;
    disabled?: boolean;
    onChange: (v: T) => void;
}) {
    const { t } = useTranslation();
    const selectId = useId();
    const labelId = label ? `${selectId}-label` : undefined;

    return (
        <div className={['output-panel-group', className].filter(Boolean).join(' ')}>
            {label || helpContent ? (
                <span className="output-panel-label">
                    {label ? (
                        <label id={labelId} htmlFor={selectId}>
                            {label}
                        </label>
                    ) : null}
                    {helpContent ? (
                        <InfoTooltip label={label ?? t('outputPanel.details')} align={helpAlign}>
                            {helpContent}
                        </InfoTooltip>
                    ) : null}
                </span>
            ) : null}
            <select
                id={selectId}
                aria-labelledby={labelId}
                className="select-base"
                value={value}
                disabled={disabled}
                onChange={(event) => onChange(event.target.value as T)}
            >
                {options.map((opt) => (
                    <option key={opt.value} value={opt.value} disabled={opt.disabled}>
                        {opt.label}
                    </option>
                ))}
            </select>
        </div>
    );
}
