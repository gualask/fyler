import type {
    ImageExportPreviewLayout,
    PreviewImageFit,
} from '@/capabilities/document-preview/preview.types';
import type { QuarterTurn } from '@/shared/domain';

const A4_WIDTH_PT = 595;
const A4_HEIGHT_PT = 842;
const POINTS_PER_PIXEL = 72 / 96;

type ImageSize = { width: number; height: number };

/** The browser's stand-in for the native geometry of an exported image (`image_embedding/layout.rs`). */
export function browserImageExportLayout(
    image: ImageSize,
    imageFit: PreviewImageFit,
    quarterTurns: QuarterTurn,
): ImageExportPreviewLayout {
    const sideways = quarterTurns % 2 !== 0;
    const widthPt = (sideways ? image.height : image.width) * POINTS_PER_PIXEL;
    const heightPt = (sideways ? image.width : image.height) * POINTS_PER_PIXEL;

    if (imageFit === 'fit') {
        return {
            pageWidthPt: Math.ceil(widthPt),
            pageHeightPt: Math.ceil(heightPt),
            drawXPt: 0,
            drawYPt: 0,
            drawWidthPt: Math.ceil(widthPt),
            drawHeightPt: Math.ceil(heightPt),
            clipToPage: false,
            fillBackground: false,
        };
    }

    const cover = imageFit === 'cover';
    const ratios = [A4_WIDTH_PT / widthPt, A4_HEIGHT_PT / heightPt];
    const scale = cover ? Math.max(...ratios) : Math.min(...ratios);
    const drawWidthPt = widthPt * scale;
    const drawHeightPt = heightPt * scale;
    return {
        pageWidthPt: A4_WIDTH_PT,
        pageHeightPt: A4_HEIGHT_PT,
        drawXPt: (A4_WIDTH_PT - drawWidthPt) / 2,
        drawYPt: (A4_HEIGHT_PT - drawHeightPt) / 2,
        drawWidthPt,
        drawHeightPt,
        clipToPage: cover,
        fillBackground: !cover,
    };
}
