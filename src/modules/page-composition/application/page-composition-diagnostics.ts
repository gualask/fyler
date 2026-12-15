import type { useDiagnostics } from '@/shared/diagnostics';

/** Keeps an event of the workflow for a support report. */
export type RecordDiagnostic = ReturnType<typeof useDiagnostics>['record'];

export type DiagnosticEvent = Parameters<RecordDiagnostic>[0];
