import { type ReactNode, useEffect, useState } from 'react';
import { PdfCacheProvider } from '@/infrastructure/pdfjs';
import type { BatchCompressionSessionDiagnostics } from '@/shared/contracts/workflow-diagnostics';
import { useTranslation } from '@/shared/i18n';
import { ConfirmDialog } from '@/shared/ui';
import { DragOverlay } from '@/shared/ui/workspace/DragOverlay';
import { EmptyState } from '@/shared/ui/workspace/EmptyState';
import { useBatchWorkspace } from '../application';
import { type BatchWorkspaceState, hasFilesToCompress } from '../model';
import { BatchCompressionHeader } from './BatchCompressionHeader';
import { BatchSettingsPanel } from './batch-settings-panel';
import { BatchSourceList } from './batch-source-list';

/** Publishes what a support report says about this workflow: its files and its settings. */
function useBatchDiagnostics(
    state: BatchWorkspaceState,
    onDiagnosticsChange?: (snapshot: BatchCompressionSessionDiagnostics) => void,
) {
    const fileCount = state.sources.length;
    const { preset, imageOutputMode, jpegQuality } = state.settings;
    const hasDestination = state.destinationPath !== '';
    useEffect(() => {
        onDiagnosticsChange?.({
            workflow: 'batch-compression',
            fileCount,
            optimizationPreset: preset,
            imageOutput: imageOutputMode,
            jpegQuality,
            hasDestination,
        });
    }, [onDiagnosticsChange, fileCount, preset, imageOutputMode, jpegQuality, hasDestination]);
}

/** Asks before the list is dropped, by leaving or by clearing it, while files are still to compress. */
function useListLoss(state: BatchWorkspaceState, actions: { exit: () => void; clear: () => void }) {
    const [asking, setAsking] = useState<keyof typeof actions | null>(null);
    const request = (action: keyof typeof actions) => {
        if (hasFilesToCompress(state)) setAsking(action);
        else actions[action]();
    };
    return {
        asking,
        requestExit: () => request('exit'),
        requestClear: () => request('clear'),
        cancel: () => setAsking(null),
        confirm: () => {
            setAsking(null);
            if (asking) actions[asking]();
        },
    };
}

function ListLossDialog({ loss }: { loss: ReturnType<typeof useListLoss> }) {
    const { t } = useTranslation();
    if (!loss.asking) return null;
    const texts =
        loss.asking === 'exit'
            ? {
                  title: t('batch.exit.title'),
                  description: t('batch.exit.description'),
                  confirmLabel: t('batch.exit.confirm'),
              }
            : {
                  title: t('fileList.clearConfirmTitle'),
                  description: t('fileList.clearConfirmBody'),
                  confirmLabel: t('fileList.clearConfirmOk'),
              };
    return <ConfirmDialog {...texts} onCancel={loss.cancel} onConfirm={loss.confirm} />;
}

function BatchCompressionWorkspace({
    notifications,
    onDiagnosticsChange,
    onExit,
    renderSettingsMenu,
    renderAlwaysOnTopControl,
    renderProgressOverlay,
}: {
    notifications: Parameters<typeof useBatchWorkspace>[0];
    onDiagnosticsChange?: (snapshot: BatchCompressionSessionDiagnostics) => void;
    onExit: () => void;
    renderSettingsMenu: () => ReactNode;
    renderAlwaysOnTopControl: () => ReactNode;
    renderProgressOverlay: () => ReactNode;
}) {
    const { t } = useTranslation();
    const workspace = useBatchWorkspace(notifications, t);
    const { state, summary } = workspace;
    const loss = useListLoss(state, { exit: onExit, clear: workspace.clearSources });
    useBatchDiagnostics(state, onDiagnosticsChange);
    const hasImageSources = state.sources.some((source) => source.kind === 'image');
    const completedCount =
        summary.compressed + summary.alreadyOptimized + summary.skipped + summary.failed;
    const liveMessage = state.isRunning
        ? t('batch.live.running', {
              completed: state.runProgress?.completed ?? 0,
              total: state.runProgress?.total ?? 0,
          })
        : completedCount > 0
          ? t('batch.live.completed', {
                compressed: summary.compressed,
                optimized: summary.alreadyOptimized,
                skipped: summary.skipped,
                failed: summary.failed,
            })
          : '';

    return (
        <main
            className="flex h-screen min-h-0 flex-col overflow-hidden bg-ui-bg text-ui-text"
            aria-busy={workspace.isBusy}
        >
            <BatchCompressionHeader
                busy={workspace.isBusy}
                renderSettingsMenu={renderSettingsMenu}
                renderAlwaysOnTopControl={renderAlwaysOnTopControl}
                onBack={loss.requestExit}
                pendingCount={workspace.pendingCount}
                sourceCount={state.sources.length}
                onRun={workspace.run}
            />
            <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden">
                {workspace.isDragActive ? <DragOverlay /> : null}

                {state.sources.length === 0 ? (
                    <div className="absolute inset-0 z-10 flex flex-col bg-ui-bg p-3 md:p-4">
                        <EmptyState onAddFiles={workspace.addSources} />
                    </div>
                ) : (
                    <div className="workspace-layout-frame flex">
                        <div className="workspace-surface workspace-surface-source flex min-w-0 flex-1">
                            <BatchSourceList
                                sources={state.sources}
                                busy={workspace.isBusy}
                                onAddFiles={workspace.addSources}
                                onClear={loss.requestClear}
                                onRemove={workspace.removeSource}
                            />
                        </div>
                        <BatchSettingsPanel
                            settings={state.settings}
                            hasImageSources={hasImageSources}
                            destinationPath={state.destinationPath}
                            busy={workspace.isBusy}
                            summary={summary}
                            runProgress={state.runProgress}
                            onSettingsChange={workspace.changeSettings}
                            onChooseDestination={workspace.chooseDestination}
                        />
                    </div>
                )}
            </div>
            <p className="sr-only" aria-live="polite" aria-atomic="true">
                {liveMessage}
            </p>
            <ListLossDialog loss={loss} />
            {renderProgressOverlay()}
        </main>
    );
}

export function BatchCompressionWorkflow(props: Parameters<typeof BatchCompressionWorkspace>[0]) {
    return (
        <PdfCacheProvider>
            <BatchCompressionWorkspace {...props} />
        </PdfCacheProvider>
    );
}
