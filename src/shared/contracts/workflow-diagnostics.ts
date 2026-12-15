/**
 * Read-only data of the workflow the user is in, exposed to app-owned diagnostics.
 *
 * Each workflow publishes its own snapshot; the app shell presents it and never reaches into a
 * workflow's state. Values stay strings and numbers here so this contract does not make the
 * shared layer depend on a module's model types.
 */
export type MergeSessionDiagnostics = {
    workflow: 'merge';
    fileCount: number;
    finalPageCount: number;
    optimizationPreset: string;
    imageFit: string;
    /** Missing when the preset takes no quality. */
    jpegQuality?: number;
};

/** What one side of the front/back page holds; `null` while it is empty. */
type CompositionSideContent = 'image' | 'pdf-page' | null;

export type PageCompositionSessionDiagnostics = {
    workflow: 'page-composition';
    front: CompositionSideContent;
    back: CompositionSideContent;
    layout: string;
    outputFormat: string;
    optimizationPreset: string;
    jpegQuality: number;
};

export type BatchCompressionSessionDiagnostics = {
    workflow: 'batch-compression';
    fileCount: number;
    optimizationPreset: string;
    imageOutput: string;
    jpegQuality: number;
    /** Whether a destination folder is chosen: its path stays out of the report. */
    hasDestination: boolean;
};

export type WorkflowSessionDiagnostics =
    | MergeSessionDiagnostics
    | PageCompositionSessionDiagnostics
    | BatchCompressionSessionDiagnostics;
