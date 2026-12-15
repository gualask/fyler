import { useCallback, useRef, useState } from 'react';

import type { SourceFile } from '@/capabilities/document-sources';
import type { DocumentSourcesPort } from '@/capabilities/document-sources/source.port';
import type { CompositionRegionKey } from '../model';
import {
    attemptUnlock,
    EMPTY_PASSWORD_ENTRY,
    type PasswordRequest,
    passwordDialogState,
    unlockAttemptEvent,
} from './composition-password-prompt';
import type { RecordDiagnostic } from './page-composition-diagnostics';

/** Asks the password of the protected PDF chosen for a region, through the shared dialog. */
export function useCompositionPasswordPrompt({
    documentSources,
    setPdfPassword,
    focusRegion,
    record,
    onUnlocked,
}: {
    documentSources: DocumentSourcesPort;
    setPdfPassword: (fileId: string, password: string) => void;
    focusRegion: (region: CompositionRegionKey) => void;
    record: RecordDiagnostic;
    onUnlocked: (region: CompositionRegionKey, source: SourceFile) => void;
}) {
    const [request, setRequest] = useState<PasswordRequest | null>(null);
    const [entry, setEntry] = useState(EMPTY_PASSWORD_ENTRY);
    const unlockInFlightRef = useRef(false);
    const { password } = entry;

    const requestPassword = useCallback(
        (next: PasswordRequest) => {
            record({
                category: 'files',
                severity: 'info',
                message: 'Password-protected PDFs require import resolution',
                metadata: { count: 1 },
            });
            setEntry(EMPTY_PASSWORD_ENTRY);
            setRequest(next);
        },
        [record],
    );

    // Typing must not change this callback: the dialog re-takes the focus when its Escape
    // handler changes.
    const cancel = useCallback(() => {
        if (!request || unlockInFlightRef.current) return;
        record({
            category: 'files',
            severity: 'info',
            message: 'Password-protected PDF skipped during import',
        });
        void documentSources.discardPendingSources([request.file.originalPath]);
        setRequest(null);
        focusRegion(request.region);
    }, [documentSources, focusRegion, record, request]);

    const submit = useCallback(async () => {
        if (!request || !password || unlockInFlightRef.current) return;
        unlockInFlightRef.current = true;
        setEntry((current) => ({ ...current, error: null, isChecking: true }));
        const attempt = await attemptUnlock(request.file, password, (path, typed) =>
            documentSources.unlockPdfSource(path, typed),
        );
        unlockInFlightRef.current = false;
        record(unlockAttemptEvent(attempt));
        if (!attempt.unlocked) {
            setEntry((current) => ({ ...current, error: attempt.error, isChecking: false }));
            return;
        }
        setPdfPassword(attempt.source.id, password);
        setRequest(null);
        onUnlocked(request.region, attempt.source);
    }, [documentSources, onUnlocked, password, record, request, setPdfPassword]);

    return {
        requestPassword,
        passwordDialog: passwordDialogState(request, entry, {
            onPasswordChange: (typed) =>
                setEntry((current) => ({ ...current, password: typed, error: null })),
            onSubmit: () => void submit(),
            onCancel: cancel,
        }),
    };
}
