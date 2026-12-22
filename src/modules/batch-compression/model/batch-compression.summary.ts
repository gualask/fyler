import { settingsFingerprint } from './batch-compression.fingerprint';
import type { BatchFileResult, BatchSummary, BatchWorkspaceState } from './batch-compression.types';

export function summarizeResults(results: BatchFileResult[]): BatchSummary {
    const summary: BatchSummary = {
        compressed: 0,
        alreadyOptimized: 0,
        skipped: 0,
        failed: 0,
        originalBytes: 0,
        outputBytes: 0,
    };
    for (const result of results) {
        summary[result.status] += 1;
        // The two sizes compare what a run read with what it wrote: a file with no output adds to
        // neither.
        if (result.originalBytes !== undefined && result.outputBytes !== undefined) {
            summary.originalBytes += result.originalBytes;
            summary.outputBytes += result.outputBytes;
        }
    }
    return summary;
}

/**
 * Sums up the results that still hold for the current settings. The files refused when they were
 * selected count as skipped beside them, not by themselves: alone they are no outcome of a run.
 */
export function currentSummary({
    sources,
    settings,
    isRunning,
}: BatchWorkspaceState): BatchSummary {
    const results = sources.flatMap((source) =>
        source.result && source.completedFingerprint === settingsFingerprint(source, settings)
            ? [source.result]
            : [],
    );
    const summary = summarizeResults(results);
    if (isRunning || results.length > 0) {
        summary.skipped += sources.filter((source) => source.refusal).length;
    }
    return summary;
}
