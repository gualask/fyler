import type { PasswordProtectedFile } from '../source.types';

/** How an unlock failed: the password was wrong, or the PDF stayed closed for another reason. */
export type UnlockFailure = 'invalid-password' | 'unlock-failed';

/** Why the dialog is asking again for the file it shows. */
export type PasswordDialogError = UnlockFailure | 'previous-password-failed';

/**
 * Everything the dialog shows and reports back. A workflow that asks for one file at a time gives
 * a total of one: the dialog then offers nothing about the remaining files.
 */
export type ProtectedPdfPasswordDialogState = {
    open: boolean;
    file: PasswordProtectedFile | null;
    currentIndex: number;
    totalCount: number;
    password: string;
    error: PasswordDialogError | null;
    isChecking: boolean;
    tryForRemaining: boolean;
    onPasswordChange: (password: string) => void;
    onTryForRemainingChange: (value: boolean) => void;
    onSubmit: () => void;
    onSkipCurrent: () => void;
    onSkipAll: () => void;
};
