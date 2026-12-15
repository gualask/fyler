import { describe, expect, it } from 'vitest';
import { toOptimizeOptions } from './optimization-presets';

describe('merge optimization request', () => {
    it('a preset at the default quality asks for the preset alone', () => {
        expect(toOptimizeOptions('light', 92)).toEqual({ preset: 'light' });
    });

    it('a quality chosen next to a preset is asked for with it', () => {
        expect(toOptimizeOptions('balanced', 85)).toEqual({ preset: 'balanced', jpegQuality: 85 });
    });

    it('original asks for no quality, whatever was chosen before', () => {
        expect(toOptimizeOptions('original', 85)).toEqual({ preset: 'original' });
    });
});
