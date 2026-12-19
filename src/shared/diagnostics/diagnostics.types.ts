import type { WorkflowSessionDiagnostics } from '@/shared/contracts/workflow-diagnostics';

type DiagnosticSeverity = 'info' | 'warn' | 'error';
type DiagnosticCategory = 'app' | 'files' | 'export' | 'support' | 'update';

export type DiagnosticMetadataValue = string | number | boolean | null;

export interface DiagnosticEntry {
    id: string;
    timestamp: string;
    severity: DiagnosticSeverity;
    category: DiagnosticCategory;
    message: string;
    metadata?: Record<string, DiagnosticMetadataValue>;
}

/** What a caller reports; the provider stamps it into an entry. */
export type DiagnosticEvent = Omit<DiagnosticEntry, 'id' | 'timestamp'>;

/** Keeps an event for a support report. */
export type RecordDiagnostic = (event: DiagnosticEvent) => void;

export interface AppMetadata {
    appName: string;
    version: string;
    identifier: string;
    platform: string;
    arch: string;
}

export interface DiagnosticsSnapshot {
    generatedAt: string;
    app: AppMetadata;
    preferences: {
        locale: string;
        theme: 'light' | 'dark';
    };
    session: {
        alwaysOnTop: boolean;
        /** The workflow the user is in, with its own data; `null` on the home screen. */
        workflow: WorkflowSessionDiagnostics | null;
    };
    recentEvents: DiagnosticEntry[];
}
