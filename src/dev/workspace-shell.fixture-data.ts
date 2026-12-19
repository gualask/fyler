import type { SourceFile } from '@/capabilities/document-sources';
import landscapeUrl from './assets/landscape.jpg';
import sampleDocumentUrl from './assets/sample-document.pdf';
import sampleImageUrl from './assets/sample-image.jpg';

const WORKSPACE_SHELL_FIXTURE_FILES: SourceFile[] = [
    {
        id: 'fixture-pdf-contract',
        originalPath: sampleDocumentUrl,
        name: 'contract-draft.pdf',
        byteSize: 2_450_000,
        pageCount: 12,
        kind: 'pdf',
    },
    {
        id: 'fixture-pdf-invoice',
        originalPath: sampleDocumentUrl,
        name: 'invoice-042.pdf',
        byteSize: 840_000,
        pageCount: 3,
        kind: 'pdf',
    },
    {
        id: 'fixture-image-receipt',
        originalPath: sampleImageUrl,
        name: 'receipt.jpg',
        byteSize: 480_000,
        pageCount: 1,
        kind: 'image',
    },
    {
        id: 'fixture-image-scan',
        originalPath: landscapeUrl,
        name: 'notes-scan.png',
        byteSize: 1_120_000,
        pageCount: 1,
        kind: 'image',
    },
    {
        id: 'fixture-pdf-report',
        originalPath: sampleDocumentUrl,
        name: 'monthly-report.pdf',
        byteSize: 5_600_000,
        pageCount: 28,
        kind: 'pdf',
    },
];

export function createWorkspaceShellFixtureFiles(): SourceFile[] {
    return WORKSPACE_SHELL_FIXTURE_FILES.map((file) => ({ ...file }));
}
