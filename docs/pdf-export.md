# PDF export and optimization

This reference documents Fyler's current document-output behavior and the reasoning behind its PDF
and raster optimization policies.

## Scope

Fyler has three output paths:

- **Create a PDF** composes selected PDF pages and imported images into one PDF.
- **Front/back documents** positions two image sources on one A4 page and writes PDF or JPEG.
- **Batch compression** optimizes each supported PDF or raster image independently.

The sections below describe shared policy first and then the behavior specific to each path.

## Goal

The export pipeline prioritizes **correct PDF output** over maximum compression.
Optimization is optional and best-effort, but it must never make the resulting
document invalid.

The implementation is intentionally split into small responsibilities:

- PDF composition builds and saves documents
- imported image handling decides how image files become PDF pages
- PDF image optimization only touches image streams already embedded in a PDF

This separation keeps the flow understandable and reduces the risk of hidden
coupling between unrelated steps.

## Create-a-PDF export path

Fyler builds the exported PDF in a single pass with an incremental composer:

- pages are appended in the exact order requested by the user
- duplicates are allowed and represented explicitly in the output
- the composer copies only the object graph that is actually referenced by the
  exported pages (content, resources, XObjects, fonts, …)
- objects coming from the same source PDF are memoized so repeated references
  are not duplicated unnecessarily in the output

This design avoids building many intermediate documents and merging them later.
The main advantage is lower peak memory and fewer structural transformations
that can accidentally drop inherited properties.

### What an export says about its sources

An original can be moved, replaced, or damaged after it was added. When Create a PDF or a front/back
document cannot read one, the export stops and the message names the file. The backend tells it only
by its ID (`source_unreadable`) and the frontend adds the name (`withSourceName` in
`src/shared/errors/app-error.ts`), so that the name reaches the screen and not the bug report.

A digital signature holds only for the exact file that was signed. Create a PDF takes the pages of a
signed PDF, and once the export is done says that the signatures are not valid in the new one. What
the other workflows do, and why, is in `src-tauri/src/shared/pdf/signature.rs`.

### Copying a PDF page correctly

PDF pages can inherit properties from their page tree parents. To avoid
viewer-dependent behavior and subtle rendering bugs, Fyler materializes the
effective page dictionary before copying it:

- page `Resources` are built as an effective merged view (parent resources are
  preserved, page resources override only the relevant entries)
- `MediaBox` (and related box keys when present) are materialized if inherited
- `Rotate` is materialized if inherited, then combined with the user-requested
  rotation delta

The output contains a minimal, deterministic page tree and catalog. It does not
attempt to preserve interactive structures (forms/outlines) from input PDFs.

### Imported images

Imported image files become pages directly inside the final document:

- JPEG and PNG images can use a [fast path](#jpeg-and-png-fast-path) that embeds the data of the
  source file directly
- other imported images are decoded, optionally rotated, then encoded according
  to the selected export preset
- the page geometry is derived from the chosen fit mode (`fit`, `contain`,
  `cover`)
- the resulting image XObject and content stream are inserted into the final PDF

This keeps the image policy independent from the rest of the PDF-copy logic,
while avoiding intermediate “mini-PDF” construction for each image.

## Save strategy

Fyler saves exported PDFs with a classic, compatibility-first serializer and
compresses stream data before writing.

This is intentional. A previous attempt to use object streams / modern PDF
serialization produced files that were technically writable but not reliably
openable in real viewers such as PDFKit on macOS. The current writer is more
conservative, but it is the stable production choice.

Current rule:

- use classic save
- prune unused objects
- renumber objects
- never depend on object streams for reaching the target file size

Classic save writes every object on its own and keeps the cross-reference format of the document.
A document Fyler builds (Create a PDF, front/back) is PDF 1.5 with a cross-reference stream; a file
batch compression rewrites keeps the version and the cross-reference table or stream it came with.

Most meaningful size reduction comes from image handling, not from aggressive
container-level rewriting.

## Imported image files: image -> PDF policy

Imported image files and images already embedded inside PDFs are treated as two
different problems.

For imported image files, Fyler uses a dedicated policy module with three steps:

1. inspect the source image
2. decide the embed policy
3. encode the raster that becomes the page XObject

This lives outside the PDF composition module on purpose.

### Source inspection

Fyler inspects a workflow-neutral source descriptor containing the detected
format, dimensions, alpha information, and [color profile](#color-profiles).
The embedding policy uses that descriptor directly: JPEG and WebP take the lossy path, while PNG, BMP, and
other decoded formats take the conservative lossless-or-unknown path.

The policy does not try to preserve original bytes. It preserves the **content
class** of the source whenever the preset asks for conservative behavior.

### Files with several pictures

An animated GIF, PNG, or WebP is used for its first picture, which stands for the rest. The first
page of a document does not: a TIFF with several pages is refused at import instead of losing the
others in silence. A thumbnail or a transparency mask inside a TIFF is not a page
(`is_multi_page_tiff` in `src-tauri/src/shared/raster_compression/source/tiff.rs`).

### Preset behavior

Current preset policy for imported image pages:

- `Original`
  - JPEG sources are embedded as-is when no resize is required
  - lossless or unknown sources keep every pixel inside the PDF (except WebP), in one of the
    [lossless encodings](#lossless-encoding)
- `Light`
  - same conservative philosophy as `Original`
  - JPEG sources are embedded as-is when no resize is required and no JPEG quality was chosen
  - lossless or unknown sources are not forced into JPEG (except WebP)
- `Balanced`
  - imported image pages default to JPEG quality 92 at a 170 DPI target
- `Compact`
  - imported image pages default to JPEG quality 92 at a 120 DPI target

WebP semantic note:

- PDFs cannot embed WebP directly.
- To avoid huge raw RGB streams (and expensive container compression work),
  WebP sources are encoded as JPEG quality 92 for the final PDF. Presets differ
  in their target DPI, not their automatic JPEG quality.

Important semantic note:

- `Original` does **not** mean "preserve the exact source bytes"
- it means "preserve the nature of the content and avoid aggressive conversion"

This avoids the previous failure mode where a JPEG source image could become a
huge raw RGB stream inside the final PDF.

### JPEG and PNG fast path

When no downscale and no metadata orientation transform is required, Fyler embeds the data of the
source file directly in the PDF image XObject:

- a JPEG keeps its bitstream (`DCTDecode`), unless a quality was chosen
- an opaque PNG keeps its deflated rows (`FlateDecode` with a PNG predictor) under `Original` and
  `Light`, when it is eight-bit gray or RGB, not interlaced, and its rows take no more than nine
  tenths of their raw size (`PngRows::are_loosely_packed`): a file saved without compression would
  make the PDF as large

This avoids unnecessary re-encode work, and for a JPEG generational quality loss. The image takes in
the PDF the space it takes in its file.

A PNG is decoded all the same, though its pixels are not used: a file damaged after its import must
fail the export, not enter the document.

In any other case Fyler decodes and re-encodes. An image stored as gray stays gray in either
encoding: in RGB it would hold every sample three times. `Raster::from_image` in
`src-tauri/src/shared/raster_compression/raster.rs` owns this rule, for batch compression too.

### Lossless encoding

A lossless source that is decoded — a PNG with transparency, a palette, a new size, or loosely
packed rows, a BMP, a TIFF — is deflated with or without PNG row filters. The filters make
photographs and gradients smaller and flat graphics, such as screenshots, larger, so a quick pass
with each decides (`encode_lossless` in `src-tauri/src/shared/pdf/image_embedding/encode.rs`).

### Color profiles

The profile of an imported image goes wherever its pixels go, so that they keep their look: a photo
from a phone is usually in Display P3, and its reds would fade if it were read as sRGB.

- RGB pixels keep their values and their ICC profile. In a PDF the image becomes `ICCBased`, and the
  images with the same profile share one copy of it (`DocumentProfiles`). Previews and the JPEG, PNG,
  and WebP files of batch compression embed it.
- The background that replaces transparency in a JPEG is picked in sRGB, and takes the values that
  show it in the profile of the image.
- Gray and CMYK sources that must be decoded are converted to sRGB, and leave their profile behind: a
  gray one stays gray, a CMYK one becomes RGB. A gray source on the fast path keeps its profile.
- An image without a profile, or with a damaged one, is read as before. So is a CMYK TIFF, whose
  decoder gives RGB pixels already.

`ColorProfile` in `src-tauri/src/shared/raster_compression/color_profile.rs` owns the reading and the
conversion.

### Alpha handling

For imported image pages, alpha is currently flattened on white before the final
PDF image is encoded.

This is a deliberate simplification:

- imported images become standalone pages
- Fyler does not currently need full PDF alpha composition for this path
- supporting `SMask` here would add substantial complexity for limited product value

This choice is acceptable for the current product shape, but it should be
revisited if Fyler later supports richer compositing scenarios.

### Target-DPI resizing

A compressing preset carries a target DPI. An export request names a preset and never a DPI of its
own.

An image is reduced only when the page draws it at more than 25 DPI over the target, and then down
to the target: closer than that, the picture would get softer to save next to nothing. One rule
decides for the images imported in Create a PDF and front/back PDFs and for the
[images already embedded in PDFs](#layout-aware-resizing)
(`src-tauri/src/shared/pdf/resolution.rs`). A front/back JPEG is a single picture of the whole page,
drawn at the target DPI.

For an imported image, the target size is derived from:

- the selected image fit mode (`fit`, `contain`, `cover`)
- the resulting drawn size in PDF points
- the preset's target DPI

Only downscaling is performed (never upscaling).

### Rotation handling

For imported pages that take the fast path, quarter-turn rotation is applied via a PDF
transform matrix in the page content stream (without rotating pixels).

## Images already embedded in PDFs

Optimization of image streams already present in a PDF is handled separately
from the imported-image policy.

The optimizer is split into three steps:

1. analyze actual image usage in the page content streams
2. build an optimization plan
3. decode, resize and rewrite only the selected candidates

### Layout-aware resizing

The key rule is that resizing is based on **effective DPI**, not on a blind
percentage reduction.

For each image usage, Fyler measures the size at which that image is actually
drawn on the final page and derives the effective DPI from:

- source pixel dimensions
- drawn size in PDF points

The lowest one, where the image is drawn largest, goes through the [rule on the target
DPI](#target-dpi-resizing). This allows the optimizer to reduce only genuinely oversized images and
avoid destroying already small assets.

### Supported embedded-image scope

The optimizer currently supports these embedded PDF image cases:

- `DeviceGray`
- `DeviceRGB`
- `DeviceCMYK`
- `ICCBased` with one, three, or four components
- raw streams with simple supported filters
- JPEG streams (`DCTDecode`)
- images with an `SMask` of their same size that only says how opaque each pixel is

It skips risky or unsupported cases, including:

- images with a `Mask` or with any other `SMask`, such as one with a `Matte`, which is part of the
  colors
- the images a mask is made of, also when the soft mask of a graphics state draws them: compression
  noise in a mask shows as specks around what it cuts out
- other color spaces, and ICC profiles with a `Range` of their own, such as Lab: a JPEG would mix
  their lightness with their color
- unsupported filters
- unsupported bit depths
- JPEG streams whose `ColorTransform` says that the colors are stored in another way than the JPEG
  itself does: the decoder reads only the JPEG, and would take them for others
- ambiguous or risky stream structures

The pixels that a soft mask hides are usually black. Before a masked image is resized or encoded they
take the color of the visible pixels around them (`hidden_pixels.rs`), or they would darken the
border of what the mask shows. The mask itself is never rewritten.

A rewritten image keeps its color space entry, and so its ICC profile: samples are never converted
from one color space to another.

The optimizer never blocks export if a single candidate cannot be optimized.

### Re-encoding policy

For embedded PDF images, Fyler does not re-encode blindly.

It can:

- resize
- change the encoding to JPEG
- keep the original stream if the rewritten result is not meaningfully smaller

This last rule is important. Compression work that does not materially reduce
size is discarded instead of replacing the source stream for no reason.

## Front/back document output

The front/back workflow requires both A4 regions to contain either an imported image or one selected
PDF page. A region takes one file at a time, and the same file can be on both sides. A selected PDF
page is first rendered to a bounded JPEG raster and registered as a temporary source. The backend
owns the authoritative portrait or landscape A4 geometry and applies the same compression settings
to both regions.

PDF output uses the positioned-image composer and the compatibility-first atomic save path. JPEG
output renders the same layout directly to one raster file, in sRGB because the two images can come
with different [color profiles](#color-profiles). Both formats support quarter-turn source
rotation; the preview uses the same backend geometry as export.

## Batch compression

Batch compression allocates collision-safe output names before starting work and processes at most
two sources concurrently. Every source produces an independent `compressed`, `already optimized`,
`skipped`, or `failed` result.

A file of a type batch compression does not take never enters the list. One of the right type that
would have no output enters it already marked with the reason, and no run is asked for it: a PDF that
needs a password, that is digitally signed, or that is over the size limit, an animated image, a file
that cannot be read or whose content is of another type (`inspect_source` in
`src-tauri/src/modules/batch_compression/application/inspection.rs`). A run repeats these checks,
because a file can change after it is selected.

A PDF larger than 512 MiB, or an image larger than 256 MiB, 64 MiB for WebP, is not read. The limits
of images are in `src-tauri/src/shared/raster_compression/source/limits.rs` and hold for every
workflow. The one of PDFs is `MAX_PDF_SOURCE_BYTES` in
`src-tauri/src/modules/batch_compression/application/pdf/mod.rs` and belongs to batch compression
alone: Create-a-PDF and front/back set no PDF size limit. Two PDFs are compressed together only when
their sizes add up to no more than that limit.

For PDFs, the standalone optimizer applies the selected image-optimization policy, removes
unreferenced objects, renumbers the remaining object graph, and compresses eligible unfiltered
streams without changing page order. It keeps the original file unless the candidate is at least 5%
smaller. Digitally signed PDFs are skipped, and so are the ones that need a password. A PDF whose
protection only restricts what a reader may do opens without one: it is compressed, then encrypted
again with the passwords and the permissions it came with. The result says how many images should
have been optimized and could not be; the images left alone on purpose are not counted.

For raster images, JPEG, PNG, static WebP, and BMP are supported. Images may keep their supported
source format or convert to JPEG; conversion flattens transparency onto the selected background. An
animated PNG or WebP is skipped, since an output would keep only its first picture. When keeping the
source format, Fyler retains the original bytes if the encoded candidate would not be meaningfully
smaller.

## Presets

User-facing presets remain simple:

- `Original`
- `Light`
- `Balanced`
- `Compact`

Only Create-a-PDF offers `Original`. Batch compression rejects it, because a batch run must have an
active compression policy, and front/back offers the three compressing presets only.

Create-a-PDF and front/back workflows default to `Light`; batch compression defaults to `Balanced`.

Reasoning:

- it reduces oversized content without surprising users
- it preserves content class better than `Balanced`
- it is a safer default for non-expert users

`Balanced` remains the better "shareable PDF" preset, but it is more opinionated
because it can push imported image pages toward JPEG output more aggressively.

### JPEG quality

Every workflow pairs the preset with a JPEG quality, one of `JPEG_QUALITY_VALUES` in
`src/capabilities/compression-profiles/compression-profile-options.ts`. The preset decides the
resolution; the quality decides how hard re-encoded images are compressed. The backend resolves the
pair in `src-tauri/src/shared/raster_compression/profile.rs`: a quality sent with a preset is
used, and a request without a quality leaves it automatic (`AUTOMATIC_LOSSY_QUALITY`).

Create-a-PDF and front/back send the default quality (`DEFAULT_JPEG_QUALITY`) as no quality at all,
so the automatic policy applies and the [fast path](#jpeg-and-png-fast-path) stays available: they
compose a new document, where re-encoding a JPEG the preset would not resize would only cost
quality.

Batch compression always sends the selected quality, the default included, because its only job is
to make existing files smaller. With a quality, the optimizer recompresses every image it can
rewrite inside a PDF, also one the preset would not resize, under the
[re-encoding policy](#re-encoding-policy); left automatic, it would skip a JPEG that is already
within the preset's resolution.

`Original` takes no quality, and Create-a-PDF disables the control with it.

## Why this direction

The chosen tradeoff is:

- stable export first
- optimization isolated behind well-defined boundaries
- no aggressive PDF rewriting unless compatibility is proven
- size reduction driven mainly by image handling

In other words, Fyler avoids clever PDF tricks in the hot path unless the code
is well understood, explicitly scoped, and covered by regression tests.

## Regression coverage

The export code now has regression tests around the failures that actually
happened during development:

- single-page exports must not keep unused payloads from the source PDF
- image + PDF merges must not drag the full original PDF payload
- target-DPI-only optimization must really run
- optimized PDFs must still save and reload correctly
- imported JPEGs in `Original` must stay JPEG-backed
- imported PNGs in `Balanced` must switch to JPEG as intended
- imported PNGs in `Original` must keep every pixel
- save must not rely on object streams

These tests are important because the export path is correctness-critical and
small mistakes tend to surface as either invalid PDFs or unexpectedly large
files.
