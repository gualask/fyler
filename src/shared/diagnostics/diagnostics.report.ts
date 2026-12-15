import { formatDiagnosticMetadataInline } from './diagnostics.metadata';
import type { DiagnosticsSnapshot } from './diagnostics.types';

type SessionWorkflow = DiagnosticsSnapshot['session']['workflow'];

/** The lines of the workflow the user is in: each workflow has its own data. */
function workflowLines(workflow: SessionWorkflow): string[] {
    if (!workflow) return ['- Task: none'];

    const task = `- Task: ${workflow.workflow}`;
    switch (workflow.workflow) {
        case 'merge':
            return [
                task,
                `- Files loaded: ${workflow.fileCount}`,
                `- Final pages: ${workflow.finalPageCount}`,
                `- Optimization preset: ${workflow.optimizationPreset}`,
                `- Image fit: ${workflow.imageFit}`,
                `- JPEG quality: ${workflow.jpegQuality ?? 'auto'}`,
            ];
        case 'page-composition':
            return [
                task,
                `- Front: ${workflow.front ?? 'empty'}`,
                `- Back: ${workflow.back ?? 'empty'}`,
                `- Layout: ${workflow.layout}`,
                `- Output format: ${workflow.outputFormat}`,
                `- Optimization preset: ${workflow.optimizationPreset}`,
                `- JPEG quality: ${workflow.jpegQuality}`,
            ];
        case 'batch-compression':
            return [
                task,
                `- Files loaded: ${workflow.fileCount}`,
                `- Optimization preset: ${workflow.optimizationPreset}`,
                `- Image format: ${workflow.imageOutput}`,
                `- JPEG quality: ${workflow.jpegQuality}`,
                `- Destination: ${workflow.hasDestination ? 'set' : 'not set'}`,
            ];
    }
}

export function formatDiagnosticsReport(snapshot: DiagnosticsSnapshot): string {
    const lines = [
        'Fyler Diagnostics',
        '',
        `Generated: ${snapshot.generatedAt}`,
        '',
        'App',
        `- Name: ${snapshot.app.appName}`,
        `- Version: ${snapshot.app.version}`,
        `- Identifier: ${snapshot.app.identifier}`,
        `- Platform: ${snapshot.app.platform}`,
        `- Architecture: ${snapshot.app.arch}`,
        '',
        'Preferences',
        `- Locale: ${snapshot.preferences.locale}`,
        `- Theme: ${snapshot.preferences.theme}`,
        '',
        'Session',
        `- Always on top: ${snapshot.session.alwaysOnTop ? 'on' : 'off'}`,
        ...workflowLines(snapshot.session.workflow),
        '',
        'Recent Events',
    ];

    if (!snapshot.recentEvents.length) {
        lines.push('- No recent events recorded.');
    } else {
        for (const entry of [...snapshot.recentEvents].reverse()) {
            lines.push(
                `- [${entry.timestamp}] ${entry.severity.toUpperCase()} ${entry.category}: ${entry.message}${formatDiagnosticMetadataInline(entry.metadata)}`,
            );
        }
    }

    return lines.join('\n');
}
