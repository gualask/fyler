import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test, vi } from 'vitest';
import type { BasicOptimizationPreset } from '@/modules/merge/model';
import { OptimizationSection } from './OptimizationSection';

vi.mock('@/shared/i18n', () => ({
    useTranslation: () => ({
        t: (key: string) => key,
    }),
}));

function renderSection(optimizationPreset: BasicOptimizationPreset) {
    return renderToStaticMarkup(
        createElement(OptimizationSection, {
            optimizationPreset,
            jpegQuality: 92,
            onJpegQualityChange: () => undefined,
            onOptimizationPresetChange: () => undefined,
        }),
    );
}

function selects(markup: string) {
    return markup.match(/<select[^>]*>[\s\S]*?<\/select>/g) ?? [];
}

test('offers the presets and a JPEG quality next to them, with no manual mode', () => {
    const found = selects(renderSection('light'));
    const [presets = '', quality = ''] = found;

    expect(found).toHaveLength(2);
    expect(presets.match(/<option value="[^"]*"/g)).toEqual([
        '<option value="original"',
        '<option value="light"',
        '<option value="balanced"',
        '<option value="compact"',
    ]);
    expect(quality.match(/<option value="[^"]*"/g)).toEqual([
        '<option value="95"',
        '<option value="92"',
        '<option value="90"',
        '<option value="85"',
    ]);
    expect(quality).not.toMatch(/<select[^>]*disabled/);
});

test('the quality cannot be chosen with original, which re-encodes nothing', () => {
    const [, quality = ''] = selects(renderSection('original'));

    expect(quality).toMatch(/<select[^>]*disabled/);
});
