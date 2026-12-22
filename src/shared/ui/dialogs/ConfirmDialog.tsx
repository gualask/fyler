import { useId, useRef } from 'react';
import { useTranslation } from '@/shared/i18n';
import { useModalFocus } from '../hooks/modal-focus.hook';

/**
 * Asks before something is lost. The focus starts on "Cancel", which Esc stands for too; a click
 * beside the dialog does nothing, since it can be a slip.
 */
export function ConfirmDialog({
    title,
    description,
    confirmLabel,
    onCancel,
    onConfirm,
}: {
    title: string;
    description: string;
    confirmLabel: string;
    onCancel: () => void;
    onConfirm: () => void;
}) {
    const { t } = useTranslation();
    const titleId = useId();
    const descriptionId = useId();
    const ref = useRef<HTMLDivElement | null>(null);
    useModalFocus({ containerRef: ref, onEscape: onCancel });
    return (
        <div className="dialog-backdrop dialog-backdrop-padded dialog-backdrop-strong">
            <div
                ref={ref}
                role="alertdialog"
                aria-modal="true"
                aria-labelledby={titleId}
                aria-describedby={descriptionId}
                tabIndex={-1}
                className="dialog-panel dialog-panel-bordered w-full max-w-md rounded-2xl p-6 outline-none"
            >
                <h2 id={titleId} className="text-lg font-semibold text-ui-text">
                    {title}
                </h2>
                <p id={descriptionId} className="mt-2 text-sm leading-6 text-ui-text-dim">
                    {description}
                </p>
                <div className="mt-6 flex justify-end gap-2">
                    <button type="button" className="btn-ghost" onClick={onCancel}>
                        {t('dialogs.cancel')}
                    </button>
                    <button type="button" className="btn-danger" onClick={onConfirm}>
                        {confirmLabel}
                    </button>
                </div>
            </div>
        </div>
    );
}
