import { createContext } from 'react';

import type { DiagnosticEntry, RecordDiagnostic } from './diagnostics.types';

export interface DiagnosticsContextValue {
    entries: DiagnosticEntry[];
    record: RecordDiagnostic;
}

export const DiagnosticsContext = createContext<DiagnosticsContextValue | null>(null);
