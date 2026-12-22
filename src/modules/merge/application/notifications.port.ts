import type { MergeResult } from '../model/merge.types';

/**
 * Notification surface consumed by the active merge workflow.
 *
 * The app shell implements this port, while merge owns its loading lifecycle and export outcomes.
 */
export type MergeNotificationsApi = {
    isBusy: boolean;
    loadingMessage: string | null;
    loadingProgress?: number;
    loadingProgressLabel?: string;
    loadingElapsedTimeLabel?: string;

    beginOpeningFiles: () => boolean;
    finishOpeningFiles: () => void;
    beginMerge: () => boolean;
    /** Ends the merge as completed: its progress closes on a full bar. */
    completeMerge: () => void;
    /** Ends the merge unless `completeMerge` already did. */
    finishMerge: () => void;

    /** Says that the export completed, and what in its result deserves a word. */
    showExportCompleted: (outcome: MergeResult) => void;

    showError: (error: unknown) => void;
    showToast: (tone: 'success' | 'warning', message: string) => void;
};
