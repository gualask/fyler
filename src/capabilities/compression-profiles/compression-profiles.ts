/**
 * Every named preset, in the order a workflow offers them. The native policy decides what each
 * one does.
 */
export const BASIC_COMPRESSION_PRESETS = ['original', 'light', 'balanced', 'compact'] as const;

export type BasicCompressionPreset = (typeof BASIC_COMPRESSION_PRESETS)[number];
