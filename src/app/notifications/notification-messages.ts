import type { SkippedFileReason } from '@/capabilities/document-sources';
import type { MergeResult } from '@/modules/merge/model';
import { getErrorMessage, parseAppErrorPayload, toInterpolationValues } from '@/shared/errors';
import type { InterpolationValues, PluralBaseKey, TranslationKey } from '@/shared/i18n';

import type { AppStatusPayload } from './app-events.types';
import type { AppStatusTone } from './app-notifications.types';

type Translator = (key: TranslationKey, values?: InterpolationValues) => string;
type PluralTranslator = (
    baseKey: PluralBaseKey,
    count: number,
    values?: InterpolationValues,
) => string;

const IMPORT_WARNING_KEYS = {
    unsupported_format: 'status.importWarning.unsupportedFormat',
    multi_page_tiff: 'status.importWarning.multiPageTiff',
    read_error: 'status.importWarning.readError',
    path_error: 'status.importWarning.pathError',
} as const satisfies Record<SkippedFileReason, PluralBaseKey>;

function isSkippedFileReason(reason: string): reason is SkippedFileReason {
    return Object.hasOwn(IMPORT_WARNING_KEYS, reason);
}

export function formatImportWarning(payload: AppStatusPayload, tp: PluralTranslator): string {
    const reasons = new Set(payload.preview.map((skipped) => skipped.reason));
    if (reasons.size === 1) {
        const [reason] = reasons;
        if (reason && isSkippedFileReason(reason)) {
            return tp(IMPORT_WARNING_KEYS[reason], payload.skippedCount);
        }
    }

    return tp('status.importWarning.generic', payload.skippedCount);
}

/** A message on screen, with the tone it is told in. */
export type StatusNotice = { message: string; tone: AppStatusTone };

/**
 * Says that an export completed, and what its result has to tell. Whatever it adds to the plain
 * message makes it a warning. A front/back document has no result to tell about: it is `null`.
 */
export function exportCompletedNotice(
    result: MergeResult | null,
    t: Translator,
    tp: PluralTranslator,
): StatusNotice {
    const plain = t('status.exportCompleted');
    const failedCount = result?.optimizationFailedCount ?? 0;
    const completed = failedCount > 0 ? tp('status.optimizationWarning', failedCount) : plain;
    const message = result?.hasSignedSources
        ? `${completed} ${t('status.signaturesNotValid')}`
        : completed;
    return { message, tone: message === plain ? 'success' : 'warning' };
}

const STATUS_DURATION_MS = 4000;
const LONG_STATUS_DURATION_MS = 8000;
/** About what is read at ease in the shorter time. */
const LONG_STATUS_LENGTH = 60;

/** How long a message stays on screen: one of two sentences needs more time to be read. */
export function statusDurationMs(message: string): number {
    return message.length > LONG_STATUS_LENGTH ? LONG_STATUS_DURATION_MS : STATUS_DURATION_MS;
}

const APP_ERROR_CODE_TO_I18N_KEY = {
    page_out_of_range: 'errors.page_out_of_range',
    source_not_found: 'errors.source_not_found',
    source_unreadable: 'errors.source_unreadable',
    open_pdf_failed: 'errors.open_pdf_failed',
    password_required_pdf: 'errors.password_required_pdf',
    invalid_pdf_password: 'errors.invalid_pdf_password',
    no_documents_to_merge: 'errors.no_documents_to_merge',
    page_missing_mediabox: 'errors.page_missing_mediabox',
    invalid_export_item_kind: 'errors.invalid_export_item_kind',
    output_path_not_authorized: 'errors.output_path_not_authorized',
} as const satisfies Record<string, TranslationKey>;

type AppErrorCode = keyof typeof APP_ERROR_CODE_TO_I18N_KEY;

function isAppErrorCode(code: string): code is AppErrorCode {
    return Object.hasOwn(APP_ERROR_CODE_TO_I18N_KEY, code);
}

export function formatUserFacingError(error: unknown, t: Translator): string {
    const payload = parseAppErrorPayload(error);
    if (!payload) return getErrorMessage(error);

    if (isAppErrorCode(payload.code)) {
        return t(APP_ERROR_CODE_TO_I18N_KEY[payload.code], toInterpolationValues(payload.meta));
    }

    return t('errors.unknown');
}
