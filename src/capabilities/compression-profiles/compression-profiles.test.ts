import { describe, expect, it } from 'vitest';
import { DEFAULT_JPEG_QUALITY, explicitJpegQuality } from './compression-profile-options';

describe('compression profiles', () => {
    it('the default quality is asked for as automatic, any other as chosen', () => {
        expect(explicitJpegQuality(DEFAULT_JPEG_QUALITY)).toBeUndefined();
        expect(explicitJpegQuality(95)).toBe(95);
        expect(explicitJpegQuality(85)).toBe(85);
    });
});
