import { parseAppErrorPayload } from '@/shared/errors';
import type { UnlockFailure } from './password-dialog.types';

/** Reads a failed unlock: a wrong password, or anything else that kept the PDF closed. */
export function passwordDialogError(error: unknown): UnlockFailure {
    return parseAppErrorPayload(error)?.code === 'invalid_pdf_password'
        ? 'invalid-password'
        : 'unlock-failed';
}

/** How much a failed unlock matters to support: a wrong password is the user's to fix. */
export function unlockFailureSeverity(failure: UnlockFailure): 'warn' | 'error' {
    return failure === 'invalid-password' ? 'warn' : 'error';
}
