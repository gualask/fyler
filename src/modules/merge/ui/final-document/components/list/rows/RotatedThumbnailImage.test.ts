/// <reference types="node" />

import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { test } from 'vitest';
import { RotatedThumbnailImage } from './RotatedThumbnailImage';

test('renders the first paint already rotated', () => {
    const markup = renderToStaticMarkup(
        createElement(RotatedThumbnailImage, {
            src: 'blob:sample-image.jpg',
            alt: '',
            imageRotation: 90,
        }),
    );

    assert.match(markup, /transform:rotate\(90deg\)/);
});
