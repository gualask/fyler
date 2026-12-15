import type { ProtectedPdfPasswordDialogState } from '@/capabilities/document-sources/protected-pdf-password-dialog';
import type { PendingPasswordImport } from './protected-pdf-import.logic';

export type ProtectedPdfPasswordDialogData = Omit<
    ProtectedPdfPasswordDialogState,
    'onPasswordChange' | 'onTryForRemainingChange' | 'onSubmit' | 'onSkipCurrent' | 'onSkipAll'
>;

export const CLOSED_DIALOG: ProtectedPdfPasswordDialogData = {
    open: false,
    file: null,
    currentIndex: 0,
    totalCount: 0,
    password: '',
    error: null,
    isChecking: false,
    tryForRemaining: false,
};

export function openedDialog(
    current: ProtectedPdfPasswordDialogData,
    pending: PendingPasswordImport,
    overrides: Partial<ProtectedPdfPasswordDialogData> = {},
): ProtectedPdfPasswordDialogData {
    return {
        ...current,
        open: true,
        file: pending.queue[0] ?? null,
        currentIndex: pending.completedCount + 1,
        totalCount: pending.completedCount + pending.queue.length,
        password: '',
        error: null,
        isChecking: false,
        tryForRemaining: false,
        ...overrides,
    };
}
