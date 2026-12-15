import type { DiagnosticsSnapshot } from '@/shared/diagnostics';
import { useTranslation } from '@/shared/i18n';
import { SummaryRow } from '../SummaryRow';

type SessionWorkflow = DiagnosticsSnapshot['session']['workflow'];

/** Which task is open and what it holds: each workflow has its own rows. */
export function WorkflowContentRows({ workflow }: { workflow: SessionWorkflow }) {
    const { t } = useTranslation();
    const task = t('support.dialog.task');

    if (!workflow) return <SummaryRow label={task} value={t('support.dialog.noTask')} />;

    switch (workflow.workflow) {
        case 'merge':
            return (
                <>
                    <SummaryRow label={task} value={t('taskHome.merge.title')} wrapValue />
                    <SummaryRow label={t('support.dialog.fileCount')} value={workflow.fileCount} />
                    <SummaryRow
                        label={t('support.dialog.finalPageCount')}
                        value={workflow.finalPageCount}
                    />
                </>
            );
        case 'page-composition':
            return (
                <>
                    <SummaryRow label={task} value={t('taskHome.composition.title')} wrapValue />
                    <SummaryRow
                        label={t('support.dialog.frontSide')}
                        value={workflow.front ?? t('support.dialog.sideEmpty')}
                    />
                    <SummaryRow
                        label={t('support.dialog.backSide')}
                        value={workflow.back ?? t('support.dialog.sideEmpty')}
                    />
                </>
            );
        case 'batch-compression':
            return (
                <>
                    <SummaryRow label={task} value={t('taskHome.compression.title')} wrapValue />
                    <SummaryRow label={t('support.dialog.fileCount')} value={workflow.fileCount} />
                    <SummaryRow
                        label={t('support.dialog.destination')}
                        value={
                            workflow.hasDestination
                                ? t('support.dialog.destinationSet')
                                : t('support.dialog.destinationNotSet')
                        }
                    />
                </>
            );
    }
}

/** The output settings of the open workflow. */
export function WorkflowOutputRows({ workflow }: { workflow: NonNullable<SessionWorkflow> }) {
    const { t } = useTranslation();
    const preset = (
        <SummaryRow
            label={t('support.dialog.optimizationPreset')}
            value={workflow.optimizationPreset}
            wrapValue
        />
    );

    switch (workflow.workflow) {
        case 'merge':
            return (
                <>
                    {preset}
                    <SummaryRow label={t('support.dialog.imageFit')} value={workflow.imageFit} />
                    <SummaryRow
                        label={t('support.dialog.jpegQuality')}
                        value={workflow.jpegQuality ?? t('support.auto')}
                    />
                </>
            );
        case 'page-composition':
            return (
                <>
                    <SummaryRow
                        label={t('support.dialog.layout')}
                        value={workflow.layout}
                        wrapValue
                    />
                    <SummaryRow
                        label={t('support.dialog.outputFormat')}
                        value={workflow.outputFormat}
                    />
                    {preset}
                    <SummaryRow
                        label={t('support.dialog.jpegQuality')}
                        value={workflow.jpegQuality}
                    />
                </>
            );
        case 'batch-compression':
            return (
                <>
                    {preset}
                    <SummaryRow
                        label={t('support.dialog.imageFormat')}
                        value={workflow.imageOutput}
                        wrapValue
                    />
                    <SummaryRow
                        label={t('support.dialog.jpegQuality')}
                        value={workflow.jpegQuality}
                    />
                </>
            );
    }
}
