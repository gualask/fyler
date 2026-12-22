import { type ReactNode, useEffect, useState } from 'react';
import { ProtectedPdfPasswordDialog } from '@/capabilities/document-sources/protected-pdf-password-dialog';
import { PdfCacheProvider } from '@/infrastructure/pdfjs';
import {
    useAddFilesAction,
    useExportAction,
    useFileDrop,
    useWorkspace,
} from '@/modules/merge/application';
import { presetTakesJpegQuality, useOptimize, WorkspaceStoreProvider } from '@/modules/merge/model';
import type { MergeSessionDiagnostics } from '@/shared/contracts/workflow-diagnostics';
import { useTranslation } from '@/shared/i18n';
import { ConfirmDialog } from '@/shared/ui';
import type { MergeNotificationsApi } from '../application/notifications.port';
import { MergeWorkflowOverlays } from './MergeWorkflowOverlays';
import { useTutorial, useTutorialFilesAddedHandler } from './tutorial';
import { MainAppView } from './workspace/MainAppView';

type MergeWorkflowSettings = {
    renderSettingsMenu: (onReportBug: () => void) => ReactNode;
};

type MergeWorkflowContentProps = {
    notifications: MergeNotificationsApi;
    settings: MergeWorkflowSettings;
    onReportBug: () => void;
    onDiagnosticsChange?: (snapshot: MergeSessionDiagnostics) => void;
    renderAlwaysOnTopControl: () => ReactNode;
    renderProgressOverlay: () => ReactNode;
    onExit: () => void;
};

type WorkspaceState = ReturnType<typeof useWorkspace>;
type TutorialState = ReturnType<typeof useTutorial>;
type OptimizeState = ReturnType<typeof useOptimize>;

export type MergeWorkflowRuntime = {
    workspace: WorkspaceState;
    tutorial: TutorialState;
    optimize: OptimizeState;
    isBusy: boolean;
    isDragOver: boolean;
    handleAddFiles: () => void;
    exportMerged: ReturnType<typeof useExportAction>;
};

function isTutorialReadyForAutoStart(runtime: MergeWorkflowRuntime): boolean {
    return (
        runtime.workspace.files.length > 0 &&
        runtime.workspace.selectedFile !== null &&
        runtime.workspace.finalPages.length > 0
    );
}

function useMergeWorkflowRuntime(notifications: MergeNotificationsApi): MergeWorkflowRuntime {
    const isBusy = notifications.isBusy;
    const tutorial = useTutorial();
    const onFilesAdded = useTutorialFilesAddedHandler({ tutorial });
    const workspace = useWorkspace({ onFilesAdded });
    const optimize = useOptimize();

    const exportMerged = useExportAction({
        files: workspace.files,
        finalPages: workspace.finalPages,
        editsByFile: workspace.editsByFile,
        notifications,
        optimize,
    });
    const { addPickedFiles, addDroppedFiles } = useAddFilesAction({ workspace, notifications });
    const isDragOver = useFileDrop(addDroppedFiles);

    return {
        workspace,
        tutorial,
        optimize,
        isBusy,
        isDragOver,
        handleAddFiles: addPickedFiles,
        exportMerged,
    };
}

export function MergeWorkflow({
    notifications,
    settings,
    onReportBug,
    onDiagnosticsChange,
    renderAlwaysOnTopControl,
    renderProgressOverlay,
    onExit,
}: MergeWorkflowContentProps) {
    return (
        <PdfCacheProvider>
            <MergeWorkflowContent
                notifications={notifications}
                settings={settings}
                onReportBug={onReportBug}
                onDiagnosticsChange={onDiagnosticsChange}
                renderAlwaysOnTopControl={renderAlwaysOnTopControl}
                renderProgressOverlay={renderProgressOverlay}
                onExit={onExit}
            />
        </PdfCacheProvider>
    );
}

function useMergeExit(workspace: WorkspaceState, onExit: () => void) {
    const [showExitConfirmation, setShowExitConfirmation] = useState(false);

    const requestExit = () => {
        if (workspace.files.length > 0) setShowExitConfirmation(true);
        else onExit();
    };

    const discardAndExit = () => {
        workspace.clearAllFiles();
        setShowExitConfirmation(false);
        onExit();
    };

    return {
        showExitConfirmation,
        requestExit,
        discardAndExit,
        cancelExit: () => setShowExitConfirmation(false),
    };
}

function useMergeDiagnostics(
    runtime: MergeWorkflowRuntime,
    onDiagnosticsChange?: (snapshot: MergeSessionDiagnostics) => void,
) {
    const { imageFit, jpegQuality, optimizationPreset } = runtime.optimize;
    useEffect(() => {
        onDiagnosticsChange?.({
            workflow: 'merge',
            fileCount: runtime.workspace.files.length,
            finalPageCount: runtime.workspace.finalPages.length,
            optimizationPreset,
            imageFit,
            jpegQuality: presetTakesJpegQuality(optimizationPreset) ? jpegQuality : undefined,
        });
    }, [
        onDiagnosticsChange,
        imageFit,
        jpegQuality,
        optimizationPreset,
        runtime.workspace.files.length,
        runtime.workspace.finalPages.length,
    ]);
}

function MergeWorkflowWorkspace({
    runtime,
    settings,
    onReportBug,
    renderAlwaysOnTopControl,
    renderProgressOverlay,
    showFinalPreview,
    setShowFinalPreview,
    onExit,
}: Omit<MergeWorkflowContentProps, 'notifications' | 'onDiagnosticsChange'> & {
    runtime: MergeWorkflowRuntime;
    showFinalPreview: boolean;
    setShowFinalPreview: (show: boolean) => void;
}) {
    return (
        <>
            <MainAppView
                renderSettingsMenu={settings.renderSettingsMenu}
                renderAlwaysOnTopControl={renderAlwaysOnTopControl}
                openReportBug={onReportBug}
                canPreview={!runtime.isBusy && runtime.workspace.finalPages.length > 0}
                tutorialStart={runtime.tutorial.start}
                canHelp={!runtime.isBusy && runtime.workspace.files.length > 0}
                exportMerged={runtime.exportMerged}
                canExport={!runtime.isBusy && runtime.workspace.finalPages.length > 0}
                isDragOver={runtime.isDragOver}
                workspace={runtime.workspace}
                handleAddFiles={runtime.handleAddFiles}
                optimize={runtime.optimize}
                setShowFinalPreview={setShowFinalPreview}
                onExit={onExit}
            />
            <MergeWorkflowOverlays
                runtime={runtime}
                renderProgressOverlay={renderProgressOverlay}
                showFinalPreview={showFinalPreview}
                setShowFinalPreview={setShowFinalPreview}
            />
        </>
    );
}

function MergeWorkflowContent({
    notifications,
    settings,
    onReportBug,
    onDiagnosticsChange,
    renderAlwaysOnTopControl,
    renderProgressOverlay,
    onExit,
}: MergeWorkflowContentProps) {
    const { t } = useTranslation();
    const runtime = useMergeWorkflowRuntime(notifications);
    const isTutorialReady = isTutorialReadyForAutoStart(runtime);
    const [showFinalPreview, setShowFinalPreview] = useState(false);
    const exit = useMergeExit(runtime.workspace, onExit);

    useEffect(() => {
        runtime.tutorial.maybeAutoStart(isTutorialReady);
    }, [isTutorialReady, runtime.tutorial.maybeAutoStart]);

    useMergeDiagnostics(runtime, onDiagnosticsChange);

    return (
        <WorkspaceStoreProvider store={runtime.workspace.store}>
            <main
                className="flex h-screen flex-col overflow-hidden bg-ui-bg text-ui-text"
                aria-busy={runtime.isBusy}
            >
                <MergeWorkflowWorkspace
                    runtime={runtime}
                    settings={settings}
                    onReportBug={onReportBug}
                    renderAlwaysOnTopControl={renderAlwaysOnTopControl}
                    renderProgressOverlay={renderProgressOverlay}
                    showFinalPreview={showFinalPreview}
                    setShowFinalPreview={setShowFinalPreview}
                    onExit={exit.requestExit}
                />
                <ProtectedPdfPasswordDialog state={runtime.workspace.passwordDialog} />
                {exit.showExitConfirmation ? (
                    <ConfirmDialog
                        title={t('taskHome.discardMerge.title')}
                        description={t('taskHome.discardMerge.description')}
                        confirmLabel={t('pageComposition.discard.confirm')}
                        onCancel={exit.cancelExit}
                        onConfirm={exit.discardAndExit}
                    />
                ) : null}
            </main>
        </WorkspaceStoreProvider>
    );
}
