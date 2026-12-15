import type { PasswordProtectedFile, SourceFile } from '@/capabilities/document-sources';
import {
    type PasswordDialogError,
    type ProtectedPdfPasswordDialogState,
    passwordDialogError,
    type UnlockFailure,
    unlockFailureSeverity,
} from '@/capabilities/document-sources/protected-pdf-password-dialog';
import type { CompositionRegionKey } from '../model';
import type { DiagnosticEvent } from './page-composition-diagnostics';

/** The protected PDF a region is waiting for. */
export type PasswordRequest = { region: CompositionRegionKey; file: PasswordProtectedFile };

/** What was typed for it, and how the last attempt went. */
export type PasswordEntry = {
    password: string;
    error: PasswordDialogError | null;
    isChecking: boolean;
};

export const EMPTY_PASSWORD_ENTRY: PasswordEntry = { password: '', error: null, isChecking: false };

type UnlockAttempt =
    { unlocked: true; source: SourceFile } | { unlocked: false; error: UnlockFailure };

/** Tries a password on a protected PDF; a failure says whether the password is what failed. */
export async function attemptUnlock(
    file: PasswordProtectedFile,
    password: string,
    unlock: (path: string, password: string) => Promise<SourceFile>,
): Promise<UnlockAttempt> {
    try {
        return { unlocked: true, source: await unlock(file.originalPath, password) };
    } catch (error) {
        return { unlocked: false, error: passwordDialogError(error) };
    }
}

/** What an unlock attempt leaves in a support report, in the words the merge workflow uses. */
export function unlockAttemptEvent(attempt: UnlockAttempt): DiagnosticEvent {
    return attempt.unlocked
        ? { category: 'files', severity: 'info', message: 'Password-protected PDF unlocked' }
        : {
              category: 'files',
              severity: unlockFailureSeverity(attempt.error),
              message: 'Password-protected PDF unlock failed',
          };
}

/** The shared dialog's state for the one file a region asks for: nothing remains after it. */
export function passwordDialogState(
    request: PasswordRequest | null,
    entry: PasswordEntry,
    handlers: {
        onPasswordChange: (password: string) => void;
        onSubmit: () => void;
        onCancel: () => void;
    },
): ProtectedPdfPasswordDialogState {
    return {
        open: request !== null,
        file: request?.file ?? null,
        currentIndex: 1,
        totalCount: 1,
        ...entry,
        tryForRemaining: false,
        onPasswordChange: handlers.onPasswordChange,
        onTryForRemainingChange: () => undefined,
        onSubmit: handlers.onSubmit,
        onSkipCurrent: handlers.onCancel,
        onSkipAll: handlers.onCancel,
    };
}
