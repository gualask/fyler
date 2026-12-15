import assert from 'node:assert/strict';
import { test } from 'vitest';

import { passwordDialogError, unlockFailureSeverity } from './password-dialog-error';

test('a wrong password is told apart from any other failed unlock', () => {
    assert.equal(
        passwordDialogError(JSON.stringify({ code: 'invalid_pdf_password' })),
        'invalid-password',
    );
    assert.equal(passwordDialogError({ code: 'invalid_pdf_password' }), 'invalid-password');
    assert.equal(passwordDialogError({ code: 'open_pdf_failed' }), 'unlock-failed');
    assert.equal(passwordDialogError(new Error('native bridge failed')), 'unlock-failed');
});

test('for support a wrong password is a warning and any other failed unlock an error', () => {
    assert.equal(unlockFailureSeverity('invalid-password'), 'warn');
    assert.equal(unlockFailureSeverity('unlock-failed'), 'error');
});
