import assert from 'node:assert/strict';
import { describe, test } from 'vitest';

import { settingsFingerprint } from './batch-compression.fingerprint';
import { DEFAULT_BATCH_SETTINGS } from './batch-compression.model';
import { createBatchSources } from './batch-compression.sources';
import { source } from './batch-compression.test-support';

describe('batch compression settings fingerprints', () => {
    test('PDF ignores image-only settings', () => {
        const pdf = source('document.pdf');
        const changed = {
            ...DEFAULT_BATCH_SETTINGS,
            imageOutputMode: 'convertToJpeg' as const,
            jpegBackground: [12, 34, 56] as [number, number, number],
        };

        assert.equal(
            settingsFingerprint(pdf, DEFAULT_BATCH_SETTINGS),
            settingsFingerprint(pdf, changed),
        );
    });

    test('source-format WebP ignores JPEG quality and background but not its preset', () => {
        const webp = source('photo.webp');
        const sourceFormat = {
            ...DEFAULT_BATCH_SETTINGS,
            imageOutputMode: 'keepSourceFormat' as const,
        };
        const irrelevant = {
            ...sourceFormat,
            jpegQuality: 85 as const,
            jpegBackground: [12, 34, 56] as [number, number, number],
        };
        const relevant = { ...irrelevant, preset: 'compact' as const };

        assert.equal(
            settingsFingerprint(webp, sourceFormat),
            settingsFingerprint(webp, irrelevant),
        );
        assert.notEqual(settingsFingerprint(webp, irrelevant), settingsFingerprint(webp, relevant));
    });

    test('JPEG conversion background affects transparent source formats only', () => {
        const png = source('photo.png');
        const jpeg = source('photo.jpg');
        const base = { ...DEFAULT_BATCH_SETTINGS, imageOutputMode: 'convertToJpeg' as const };
        const changed = { ...base, jpegBackground: [0, 0, 0] as [number, number, number] };

        assert.notEqual(settingsFingerprint(png, base), settingsFingerprint(png, changed));
        assert.equal(settingsFingerprint(jpeg, base), settingsFingerprint(jpeg, changed));
    });

    test('the settings that matter follow the format the image holds, not its name', () => {
        const [misnamed] = createBatchSources(
            [
                {
                    name: 'scan.jpg',
                    path: '/source/scan.jpg',
                    originalBytes: 1_000,
                    imageFormat: 'png',
                },
            ],
            new Set(),
            () => 'scan',
        );
        const convert = { ...DEFAULT_BATCH_SETTINGS, imageOutputMode: 'convertToJpeg' as const };
        const darker = { ...convert, jpegBackground: [0, 0, 0] as [number, number, number] };
        const keep = { ...DEFAULT_BATCH_SETTINGS, imageOutputMode: 'keepSourceFormat' as const };
        const otherQuality = { ...keep, jpegQuality: 85 as const };

        assert.notEqual(
            settingsFingerprint(misnamed, convert),
            settingsFingerprint(misnamed, darker),
        );
        assert.equal(
            settingsFingerprint(misnamed, keep),
            settingsFingerprint(misnamed, otherQuality),
        );
    });
});
