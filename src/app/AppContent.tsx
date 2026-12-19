import { useEffect, useState } from 'react';

import { useAppNotifications } from '@/app/notifications';
import {
    type ApplicationWindowPort,
    useApplicationWindowPort,
} from '@/capabilities/application-window';
import { BatchCompressionWorkflow } from '@/modules/batch-compression';
import { MergeWorkflow } from '@/modules/merge/ui';
import { PageCompositionWorkflow } from '@/modules/page-composition';
import { useSupportDiagnostics } from '@/modules/support';
import { TaskHome } from '@/modules/task-home';
import type { WorkflowSessionDiagnostics } from '@/shared/contracts/workflow-diagnostics';
import { useTheme } from '@/shared/preferences';
import { useAppMetadata } from './app-metadata.hook';
import { type AppWindowProfile, applyAppWindowProfile } from './app-window-profile';
import { AppOverlays } from './overlays/AppOverlays';
import { TimedProgressModal } from './overlays/ProgressModal';
import { AlwaysOnTopButton, useAlwaysOnTop } from './shell/always-on-top';
import { AppSettingsMenu } from './shell/settings-menu/AppSettingsMenu';
import { UpdateDialog, useAppUpdater } from './updates';

function useAppWindowProfile(
    applicationWindow: ApplicationWindowPort,
    profileName: AppWindowProfile,
) {
    useEffect(() => {
        let active = true;
        void applyAppWindowProfile(applicationWindow, profileName, () => active).catch(
            () => undefined,
        );
        return () => {
            active = false;
        };
    }, [applicationWindow, profileName]);
}

function ProgressOverlay({
    notifications,
}: {
    notifications: ReturnType<typeof useAppNotifications>;
}) {
    return (
        <TimedProgressModal
            message={
                notifications.loadingProgress === undefined ? null : notifications.loadingMessage
            }
            progress={notifications.loadingProgress}
            progressLabel={notifications.loadingProgressLabel}
            elapsedTimeLabel={notifications.loadingElapsedTimeLabel}
            completion={notifications.progressCompletion}
        />
    );
}

export function AppContent() {
    const notifications = useAppNotifications();
    const applicationWindow = useApplicationWindowPort();
    const { isDark, toggleTheme, accent, setAccent } = useTheme();
    const [operation, setOperation] = useState<AppWindowProfile>('home');
    const [workflowDiagnostics, setWorkflowDiagnostics] =
        useState<WorkflowSessionDiagnostics | null>(null);
    const appMetadata = useAppMetadata();
    const updater = useAppUpdater(notifications.showError);
    const alwaysOnTop = useAlwaysOnTop(applicationWindow, notifications.showError);
    const support = useSupportDiagnostics({
        appMetadata,
        isDark,
        isAlwaysOnTop: alwaysOnTop.isAlwaysOnTop,
        // The last snapshot of a workflow outlives it: only the open workflow's one is current.
        workflow: workflowDiagnostics?.workflow === operation ? workflowDiagnostics : null,
    });

    useAppWindowProfile(applicationWindow, operation);

    const settingsMenu = (onReportBug = support.openReportBug) => (
        <AppSettingsMenu
            isDark={isDark}
            accent={accent}
            onToggleTheme={toggleTheme}
            onSetAccent={setAccent}
            onReportBug={onReportBug}
            appVersion={appMetadata.version}
            updates={updater.control}
        />
    );

    const returnHome = () => {
        void alwaysOnTop.disable().then((didDisable) => {
            if (didDisable) setOperation('home');
        });
    };

    const workflowProps = {
        notifications,
        onDiagnosticsChange: setWorkflowDiagnostics,
        onExit: returnHome,
        renderAlwaysOnTopControl: () => (
            <AlwaysOnTopButton
                active={alwaysOnTop.isAlwaysOnTop}
                disabled={alwaysOnTop.isChangingAlwaysOnTop}
                onToggle={alwaysOnTop.toggle}
            />
        ),
        renderProgressOverlay: () => <ProgressOverlay notifications={notifications} />,
    };

    return (
        <>
            <AppOverlays notifications={notifications} support={support} />
            {operation === 'home' ? (
                <TaskHome
                    onOpenMerge={() => setOperation('merge')}
                    onOpenPageComposition={() => setOperation('page-composition')}
                    onOpenBatchCompression={() => setOperation('batch-compression')}
                    renderSettingsMenu={() => settingsMenu()}
                />
            ) : null}
            {operation === 'merge' ? (
                <MergeWorkflow
                    {...workflowProps}
                    onReportBug={support.openReportBug}
                    settings={{ renderSettingsMenu: settingsMenu }}
                />
            ) : null}
            {operation === 'page-composition' ? (
                <PageCompositionWorkflow
                    {...workflowProps}
                    renderSettingsMenu={() => settingsMenu()}
                />
            ) : null}
            {operation === 'batch-compression' ? (
                <BatchCompressionWorkflow
                    {...workflowProps}
                    renderSettingsMenu={() => settingsMenu()}
                />
            ) : null}
            {/* Last, so that it covers the settings menu its check was started from. */}
            <UpdateDialog updater={updater} workflowOpen={operation !== 'home'} />
        </>
    );
}
