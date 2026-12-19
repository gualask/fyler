import type { MergeNotificationsApi } from '@/modules/merge/application/notifications.port';

export type AppStatusTone = 'success' | 'error' | 'warning';
export type AppToastTone = 'success' | 'warning';

/** Global notification surface presented by the app shell. */
export type AppNotificationsApi = {
    statusMessage: string | null;
    statusTone: AppStatusTone | null;
    showError: (error: unknown) => void;
    showToast: (tone: AppToastTone, message: string) => void;
};

type PageCompositionNotificationsApi = AppNotificationsApi & {
    isBusy: boolean;
    beginOpeningFiles: () => boolean;
    finishOpeningFiles: () => void;
    beginPageComposition: () => boolean;
    completePageComposition: () => void;
    finishPageComposition: () => void;
    showExportCompleted: () => void;
};

/** The full bar the progress window of a completed operation closes with. */
export type ProgressCompletion = { message: string; progressLabel: string };

/** Concrete app implementation composed with workflow-owned consumer ports. */
export type NotificationsApi = AppNotificationsApi &
    MergeNotificationsApi &
    PageCompositionNotificationsApi & {
        updateOpeningFilesProgress: (completed: number, total: number) => void;
        progressCompletion: ProgressCompletion | null;
    };
