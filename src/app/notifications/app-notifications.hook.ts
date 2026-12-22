import {
    type Dispatch,
    type MutableRefObject,
    useCallback,
    useEffect,
    useReducer,
    useRef,
} from 'react';

import type { MergeResult } from '@/modules/merge/model';
import type {
    MergeOperationProgressPayload,
    MergeProgressPhase,
    PageCompositionOperationProgressPayload,
    PageCompositionProgressPhase,
} from '@/shared/contracts/operation-progress';
import { type TranslationKey, useTranslation } from '@/shared/i18n';

import type { AppStatusPayload } from './app-events.types';
import {
    type AppNotificationsAction,
    appNotificationsReducer,
    initialAppNotificationsState,
    type LoadingState,
    type OperationProgressState,
    type StatusState,
} from './app-notifications.reducer';
import type { AppToastTone, NotificationsApi, ProgressCompletion } from './app-notifications.types';
import { useGlobalErrorHandlers } from './global-error-handlers.hook';
import {
    exportCompletedNotice,
    formatImportWarning,
    formatUserFacingError,
    type StatusNotice,
    statusDurationMs,
} from './notification-messages';
import { useTauriNotificationEvents } from './tauri-notification-events.hook';

type AppNotificationsDispatch = Dispatch<AppNotificationsAction>;
type LoadingOwner = LoadingState['kind'];
type Translate = ReturnType<typeof useTranslation>['t'];
type TranslatePlural = ReturnType<typeof useTranslation>['tp'];

const MERGE_PROGRESS_TRANSLATION_KEYS = {
    'preparing-documents': 'progress.steps.preparing-documents',
    'merging-pages': 'progress.steps.merging-pages',
    'optimizing-images': 'progress.steps.optimizing-images',
    saving: 'progress.steps.saving',
} as const satisfies Record<MergeProgressPhase, TranslationKey>;

const PAGE_COMPOSITION_PROGRESS_TRANSLATION_KEYS = {
    validating: 'pageComposition.progress.validating',
    composing: 'pageComposition.progress.composing',
    saving: 'pageComposition.progress.saving',
} as const satisfies Record<PageCompositionProgressPhase, TranslationKey>;

function useStatusAutoClear(
    status: StatusState | null,
    message: string,
    dispatch: AppNotificationsDispatch,
) {
    const duration = statusDurationMs(message);
    useEffect(() => {
        if (!status) return;
        const timeoutId = window.setTimeout(() => dispatch({ type: 'clear-status' }), duration);
        return () => window.clearTimeout(timeoutId);
    }, [dispatch, duration, status]);
}

function useNotificationEventHandlers(
    dispatch: AppNotificationsDispatch,
    loadingOwnerRef: MutableRefObject<LoadingOwner | null>,
) {
    const handleError = useCallback(
        (message: string) => {
            dispatch({ type: 'show-error', message });
        },
        [dispatch],
    );

    const handleImportWarning = useCallback(
        (payload: AppStatusPayload) => {
            dispatch({ type: 'show-import-warning', payload });
        },
        [dispatch],
    );

    const handleOperationProgress = useCallback(
        (payload: MergeOperationProgressPayload | PageCompositionOperationProgressPayload) => {
            if (loadingOwnerRef.current !== 'operation-progress') return;
            dispatch({ type: 'show-operation-progress', payload });
        },
        [dispatch, loadingOwnerRef],
    );

    const handleImportProgress = useCallback(
        (completed: number, total: number) => {
            if (loadingOwnerRef.current !== 'opening-files') return;
            dispatch({ type: 'show-import-progress', completed, total });
        },
        [dispatch, loadingOwnerRef],
    );

    useGlobalErrorHandlers(handleError);
    useTauriNotificationEvents({
        onError: handleError,
        onImportWarning: handleImportWarning,
        onImportProgress: handleImportProgress,
        onOperationProgress: handleOperationProgress,
    });
}

function useNotificationActions(
    dispatch: AppNotificationsDispatch,
    loadingOwnerRef: MutableRefObject<LoadingOwner | null>,
    t: Translate,
) {
    const beginOpeningFiles = useCallback(() => {
        if (loadingOwnerRef.current !== null) return false;
        loadingOwnerRef.current = 'opening-files';
        dispatch({ type: 'show-opening-files' });
        return true;
    }, [dispatch, loadingOwnerRef]);

    const finishOpeningFiles = useCallback(() => {
        if (loadingOwnerRef.current !== 'opening-files') return;
        loadingOwnerRef.current = null;
        dispatch({ type: 'finish-opening-files' });
    }, [dispatch, loadingOwnerRef]);

    const updateOpeningFilesProgress = useCallback(
        (completed: number, total: number) => {
            if (loadingOwnerRef.current !== 'opening-files') return;
            dispatch({ type: 'show-import-progress', completed, total });
        },
        [dispatch, loadingOwnerRef],
    );

    const endOperation = useCallback(
        (operation: OperationProgressState['operation'], completed: boolean) => {
            if (loadingOwnerRef.current !== 'operation-progress') return;
            loadingOwnerRef.current = null;
            dispatch({ type: 'finish-operation', operation, completed });
        },
        [dispatch, loadingOwnerRef],
    );

    const beginMerge = useCallback(() => {
        if (loadingOwnerRef.current !== null) return false;
        loadingOwnerRef.current = 'operation-progress';
        dispatch({ type: 'show-operation-preparing', operation: 'merge' });
        return true;
    }, [dispatch, loadingOwnerRef]);

    const completeMerge = useCallback(() => endOperation('merge', true), [endOperation]);
    const finishMerge = useCallback(() => endOperation('merge', false), [endOperation]);

    const beginPageComposition = useCallback(() => {
        if (loadingOwnerRef.current !== null) return false;
        loadingOwnerRef.current = 'operation-progress';
        dispatch({ type: 'show-operation-preparing', operation: 'page-composition' });
        return true;
    }, [dispatch, loadingOwnerRef]);

    const completePageComposition = useCallback(
        () => endOperation('page-composition', true),
        [endOperation],
    );
    const finishPageComposition = useCallback(
        () => endOperation('page-composition', false),
        [endOperation],
    );

    const showExportCompleted = useCallback(
        (result: MergeResult | null = null) => {
            dispatch({ type: 'show-export-completed', result });
        },
        [dispatch],
    );

    const showError = useCallback(
        (error: unknown) => {
            dispatch({
                type: 'show-error',
                message: formatUserFacingError(error, t),
            });
        },
        [dispatch, t],
    );

    const showToast = useCallback(
        (tone: AppToastTone, message: string) => {
            dispatch({ type: 'show-toast', tone, message });
        },
        [dispatch],
    );

    return {
        beginOpeningFiles,
        updateOpeningFilesProgress,
        finishOpeningFiles,
        beginMerge,
        completeMerge,
        finishMerge,
        beginPageComposition,
        completePageComposition,
        finishPageComposition,
        showExportCompleted,
        showError,
        showToast,
    };
}

function statusNoticeFor(
    status: StatusState | null,
    t: Translate,
    tp: TranslatePlural,
): StatusNotice | null {
    if (!status) return null;
    switch (status.kind) {
        case 'error':
            return {
                message: t('status.errorPrefix', { message: status.message }),
                tone: 'error',
            };
        case 'toast':
            return { message: status.message, tone: status.tone };
        case 'export-completed':
            return exportCompletedNotice(status.result, t, tp);
        case 'import-warning':
            return { message: formatImportWarning(status.payload, tp), tone: 'warning' };
    }
}

function loadingMessageFor(loading: LoadingState | null, t: Translate): string | null {
    if (!loading) return null;
    if (loading.kind === 'opening-files') return t('progress.openingFiles');
    return operationMessageFor(loading, t);
}

function operationMessageFor(operation: OperationProgressState, t: Translate): string {
    if (operation.operation === 'page-composition') {
        return t(
            PAGE_COMPOSITION_PROGRESS_TRANSLATION_KEYS[
                operation.phase as PageCompositionProgressPhase
            ],
        );
    }
    return t(MERGE_PROGRESS_TRANSLATION_KEYS[operation.phase as MergeProgressPhase]);
}

function progressCompletionFor(
    completed: OperationProgressState | null,
    t: Translate,
): ProgressCompletion | null {
    if (!completed) return null;
    return {
        message: operationMessageFor(completed, t),
        progressLabel: operationProgressLabelFor(completed),
    };
}

function operationProgressLabelFor(operation: OperationProgressState): string {
    return `${operation.percentage}%`;
}

function loadingProgressFor(loading: LoadingState | null): number | undefined {
    if (!loading) return undefined;
    if (loading.kind === 'operation-progress') return loading.percentage;
    if (!loading.total) return undefined;
    return Math.round(((loading.completed ?? 0) / loading.total) * 100);
}

function loadingProgressLabelFor(loading: LoadingState | null, t: Translate): string | undefined {
    if (!loading) return undefined;
    if (loading.kind === 'operation-progress') return operationProgressLabelFor(loading);
    if (!loading.total) return undefined;
    return t('progress.filesProcessed', {
        completed: loading.completed ?? 0,
        total: loading.total,
    });
}

export function useAppNotifications(): NotificationsApi {
    const { t, tp } = useTranslation();
    const [state, dispatch] = useReducer(appNotificationsReducer, initialAppNotificationsState);
    const { status, loading, completedOperation } = state;
    const loadingOwnerRef = useRef<LoadingOwner | null>(loading?.kind ?? null);
    loadingOwnerRef.current = loading?.kind ?? null;

    const notice = statusNoticeFor(status, t, tp);
    useStatusAutoClear(status, notice?.message ?? '', dispatch);
    useNotificationEventHandlers(dispatch, loadingOwnerRef);
    const actions = useNotificationActions(dispatch, loadingOwnerRef, t);

    return {
        statusMessage: notice?.message ?? null,
        statusTone: notice?.tone ?? null,
        isBusy: loading !== null,
        loadingMessage: loadingMessageFor(loading, t),
        loadingProgress: loadingProgressFor(loading),
        loadingProgressLabel: loadingProgressLabelFor(loading, t),
        loadingElapsedTimeLabel:
            loading?.kind === 'opening-files' && (loading.total ?? 0) > 0
                ? t('progress.elapsedTime')
                : undefined,
        progressCompletion: progressCompletionFor(completedOperation, t),
        ...actions,
    };
}
