import { useCallback, useEffect, useMemo, useState } from 'react';
import type { WorkflowSessionDiagnostics } from '@/shared/contracts/workflow-diagnostics';
import {
    type AppMetadata,
    type DiagnosticEntry,
    type DiagnosticsSnapshot,
    formatDiagnosticsReport,
    type RecordDiagnostic,
    toDiagnosticMessage,
    useDiagnostics,
} from '@/shared/diagnostics';
import { useTranslation } from '@/shared/i18n';
import { type SupportPort, useSupportPort } from '../support.port';

interface Params {
    appMetadata: AppMetadata;
    isDark: boolean;
    isAlwaysOnTop: boolean;
    /** What the open workflow published about itself; `null` on the home screen. */
    workflow: WorkflowSessionDiagnostics | null;
}

type SnapshotOptions = Params & {
    entries: DiagnosticEntry[];
    locale: string;
};

type SaveDiagnosticsOptions = {
    defaultFilename: string;
    filterLabel: string;
};

type GitHubIssueDraft = {
    title: string;
    body: string;
};

function buildDiagnosticsSnapshot({
    appMetadata,
    entries,
    locale,
    isDark,
    isAlwaysOnTop,
    workflow,
}: SnapshotOptions): DiagnosticsSnapshot {
    return {
        generatedAt: new Date().toISOString(),
        app: appMetadata,
        preferences: {
            locale,
            theme: isDark ? 'dark' : 'light',
        },
        session: {
            alwaysOnTop: isAlwaysOnTop,
            workflow,
        },
        recentEvents: entries,
    };
}

function recordSupportError(record: RecordDiagnostic, label: string, error: unknown) {
    record({
        category: 'support',
        severity: 'error',
        message: `${label} failed: ${toDiagnosticMessage(error)}`,
    });
}

async function copyDiagnosticsReport(diagnosticsReport: string, record: RecordDiagnostic) {
    try {
        await navigator.clipboard.writeText(diagnosticsReport);
        record({
            category: 'support',
            severity: 'info',
            message: 'Diagnostics copied to clipboard',
        });
    } catch (error) {
        recordSupportError(record, 'Copy diagnostics', error);
        throw error;
    }
}

async function saveDiagnosticsReportFile(
    { defaultFilename, filterLabel }: SaveDiagnosticsOptions,
    diagnosticsReport: string,
    record: RecordDiagnostic,
    supportPort: SupportPort,
) {
    try {
        const path = await supportPort.saveTextFile(
            defaultFilename,
            filterLabel,
            diagnosticsReport,
        );
        if (path) {
            record({
                category: 'support',
                severity: 'info',
                message: 'Saved diagnostics file',
                metadata: { path },
            });
        }
        return path;
    } catch (error) {
        recordSupportError(record, 'Save diagnostics file', error);
        throw error;
    }
}

async function openNewIssue(
    { title, body }: GitHubIssueDraft,
    record: RecordDiagnostic,
    supportPort: SupportPort,
) {
    try {
        const form = await supportPort.openNewIssue(title, body);
        record({
            category: 'support',
            severity: 'info',
            message:
                form === 'prefilled'
                    ? 'Opened GitHub new issue (prefilled)'
                    : 'Opened GitHub new issue (blank fallback)',
        });
        return form;
    } catch (error) {
        recordSupportError(record, 'Open GitHub new issue', error);
        throw error;
    }
}

/**
 * Collects a `DiagnosticsSnapshot` for the support dialog and exposes user actions
 * (open/close, copy report, open GitHub issues).
 *
 * This hook also records notable events into the diagnostics stream.
 */
export function useSupportDiagnostics({ appMetadata, isDark, isAlwaysOnTop, workflow }: Params) {
    const { locale } = useTranslation();
    const { entries, record } = useDiagnostics();
    const [isSupportDialogOpen, setIsSupportDialogOpen] = useState(false);
    const supportPort = useSupportPort();

    useEffect(() => {
        record({ category: 'app', severity: 'info', message: 'App session started' });
    }, [record]);

    const diagnosticsSnapshot = useMemo<DiagnosticsSnapshot>(
        () =>
            buildDiagnosticsSnapshot({
                appMetadata,
                entries,
                locale,
                isDark,
                isAlwaysOnTop,
                workflow,
            }),
        [appMetadata, entries, isAlwaysOnTop, isDark, locale, workflow],
    );

    const openReportBug = useCallback(() => setIsSupportDialogOpen(true), []);
    const closeSupportDialog = useCallback(() => setIsSupportDialogOpen(false), []);

    const buildDiagnosticsReport = useCallback(
        () => formatDiagnosticsReport(diagnosticsSnapshot),
        [diagnosticsSnapshot],
    );

    const copyDiagnostics = useCallback(async () => {
        await copyDiagnosticsReport(buildDiagnosticsReport(), record);
    }, [buildDiagnosticsReport, record]);

    const saveDiagnosticsFile = useCallback(
        async (options: SaveDiagnosticsOptions) => {
            return saveDiagnosticsReportFile(
                options,
                buildDiagnosticsReport(),
                record,
                supportPort,
            );
        },
        [buildDiagnosticsReport, record, supportPort],
    );

    const openGitHubIssue = useCallback(
        async (draft: GitHubIssueDraft) => {
            return openNewIssue(draft, record, supportPort);
        },
        [record, supportPort],
    );

    return {
        isSupportDialogOpen,
        diagnosticsSnapshot,
        openReportBug,
        closeSupportDialog,
        copyDiagnostics,
        saveDiagnosticsFile,
        openGitHubIssue,
    };
}
