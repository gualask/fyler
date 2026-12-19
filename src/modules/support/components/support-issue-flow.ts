import type { NewIssueForm } from '../support.port';

export async function openSupportIssue({
    title,
    body,
    copyDiagnostics,
    openGitHubIssue,
}: {
    title: string;
    body: string;
    copyDiagnostics: () => Promise<void>;
    openGitHubIssue: (params: { title: string; body: string }) => Promise<NewIssueForm>;
}): Promise<{
    diagnosticsCopied: boolean;
    openResult: NewIssueForm;
}> {
    let diagnosticsCopied = true;

    try {
        await copyDiagnostics();
    } catch {
        diagnosticsCopied = false;
    }

    const openResult = await openGitHubIssue({ title, body });
    return {
        diagnosticsCopied,
        openResult,
    };
}
