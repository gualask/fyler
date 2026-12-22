type DiagnosticSeverity = 'info' | 'warn';

export function classifyAddFilesResult({
    addedCount,
    skippedCount,
    emptyMessage,
}: {
    addedCount: number;
    skippedCount: number;
    /** What an import that neither added nor skipped a file means, by where the files came from. */
    emptyMessage: string;
}): {
    diagnosticSeverity: DiagnosticSeverity;
    diagnosticMessage: string;
    metadata: { addedCount: number; skippedCount: number };
} {
    if (addedCount > 0) {
        return {
            diagnosticSeverity: 'info',
            diagnosticMessage: 'Files added to workspace',
            metadata: { addedCount, skippedCount },
        };
    }

    if (skippedCount > 0) {
        return {
            diagnosticSeverity: 'warn',
            diagnosticMessage: 'Open files completed with skipped files',
            metadata: { addedCount, skippedCount },
        };
    }

    return {
        diagnosticSeverity: 'info',
        diagnosticMessage: emptyMessage,
        metadata: { addedCount, skippedCount },
    };
}
