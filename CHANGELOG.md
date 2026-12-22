# Changelog

## Unreleased

## 2.2.0 - 2026-12-22

### Added

- Front/back documents can use the same file on both sides, such as two pages of one PDF, and another
  page of the PDF that is already on a side. A protected PDF asks for its password only once.
- Batch compression accepts PDFs that open without a password but restrict printing, copying, or
  editing. The compressed copy keeps the same restrictions.

### Improved

- Importing and batch compressing several images is faster: Fyler now works on more than one at a
  time.
- Creating a PDF from several images is faster, above all when their size is reduced: Fyler now
  prepares more than one at a time. Front/back documents, PDF and JPEG, prepare their two images
  together.
- Batch compression of large JPEG images takes less time.
- Creating a PDF from PNG images with the `Original` or `Light` preset is much faster: a PNG without
  transparency is no longer compressed again, unless its file was saved with little or no
  compression. PDFs made from PNG photos are also smaller.
- Gray images stay gray in the PDFs and in the compressed files Fyler creates, which are smaller.
  Before, they were saved as color images.
- Images with an embedded color profile inside a PDF are now compressed too, and keep their profile.
  Before, a PDF made only of such images did not get any smaller.
- Images with transparency inside a PDF are now compressed too: their colors are, while what makes
  them transparent stays exact.
- JPEG previews, and JPEG images reduced inside a PDF, stay closer to the original picture.
- Front/back documents take one file for each side: the file picker selects only one, and dropping
  several files loads none and says why. Before, the others were ignored without a word.
- An animated WebP can be added to Create a PDF and front/back documents, which use its first
  picture, as they do for animated GIF and PNG images.
- Batch compression accepts PDFs up to 512 MB, twice as before, and names the limit when a PDF is over
  it.
- Batch compression says as soon as a file is added why it cannot be compressed, instead of after the
  run. A file of an unsupported type no longer enters the list.
- Batch compression shows the pages of each PDF and, after the run, how many of its images could not
  be optimized.
- When Create a PDF or a front/back document cannot read one of its files any more, the message says
  which one.
- Create a PDF warns that digital signatures are not valid in the new PDF, when it used pages of a
  signed one.
- Images only slightly over the resolution of the chosen preset keep all their detail in Create a PDF
  and front/back PDFs. Before, only the images already inside a PDF did.
- Batch compression asks before leaving or clearing the list when some files are still to compress.
- The questions that Fyler asks before losing something look and work the same everywhere: they start
  on "Cancel", are read out by screen readers, and a click outside no longer closes them. A click
  outside no longer closes the bug report either, which lost what you had written.
- Bug-report diagnostics also include the files dropped on Create a PDF, and a failure to choose the
  destination folder of batch compression.
- The button that removes a file says which one, in the lists of Create a PDF and batch compression,
  both to a screen reader and in its tooltip.

### Fixed

- Fixed photos with a color profile, such as those of most phones, losing their colors in previews,
  PDFs, front/back documents, and compressed images: reds came out faded. Gray and CMYK photos with
  a profile keep their look too.
- Fixed uncompressed CMYK images inside a PDF coming out with inverted colors when compression
  turned them into JPEG.
- Fixed some JPEG images inside a PDF coming out of compression with wrong colors, when only the PDF
  says that they are stored as plain RGB. They are now left as they are.
- Fixed faint specks appearing around shadows and cut-outs with transparency inside a PDF, whose
  masks were compressed as if they were photos.
- Fixed images stored with PNG row filters inside a PDF being left out of compression and, in Create
  a PDF, reported as not optimized.
- Fixed a TIFF with several pages entering a document with its first page only: it is now refused,
  with the reason.
- Fixed batch compression turning an animated PNG into a still image: it is now skipped, like an
  animated WebP.
- Fixed batch compression saying only that an image with too many pixels could not be compressed: it
  now says that the file is too large.
- Fixed the macOS panels to open and save files always being in English: they now follow the language
  of the Mac, when it is one of those Fyler speaks.
- Fixed files dropped on the window being added behind an open dialog.
- Fixed Esc and Tab no longer working in a dialog after a click outside it.
- Fixed long messages being cut off at the bottom of the window. They also stay on screen longer.
- Fixed a failed save of the bug-report diagnostics damaging the file it was replacing.
- Fixed two texts of the Italian interface: the page of a PDF in front/back documents was read out in
  English by screen readers, and the button that selects all pages did not agree with "pagine".

## 2.1.0 - 2026-12-19

### Added

- Pages of the final document can be reordered from the keyboard: focus a page, press Space to
  pick it up, move it with the arrow keys or Home and End, then press Space to drop it or Esc to
  put it back.
- The Settings menu shows the version of Fyler you are running and checks for updates on request. It
  also says when a check fails, and offers again an update you had put off. The Windows standalone
  build, which does not update itself, opens the page of the latest release instead.

### Improved

- Fyler downloads are smaller: sample files used only in development are no longer included.
- The update dialog warns that installing restarts Fyler when a task is open, because work that was
  not exported is lost.
- Simplified compression in Create a PDF to a preset plus a JPEG quality: the `Custom` preset and
  its manual DPI menu are gone, and choosing a quality no longer replaces the preset.
- Kept JPEG images that need no resizing or rotation unchanged in front/back PDF output at the
  default JPEG quality, instead of re-encoding them.
- Front/back documents now use the same password dialog as Create a PDF and tell a wrong password
  from a PDF that cannot be opened.
- Included front/back import, protected-PDF, preview, and export events in bug-report diagnostics.
- Bug-report diagnostics now describe the task that is open — Create a PDF, front/back, or batch
  compression — with its own files and settings, instead of always showing Create a PDF values.
- The batch compression file picker now offers only the formats it compresses: PDF, JPEG, PNG,
  WebP, and BMP.

### Fixed

- Fixed the signature of the macOS app, which was not valid: macOS could report a downloaded app as
  damaged.
- Fixed an internal error that Create a PDF could raise while showing the thumbnails of more than
  fifty images.
- Fixed the progress window of an export closing before its bar reached 100%; the bar now fills
  before the window closes.
- Fixed batch compression granting access to any file path passed to its drop handler; it now
  accepts only files that were actually dropped or picked.
- Fixed JPEG and WebP previews ignoring the EXIF orientation of a photo.
- Fixed PDF page previews ignoring the rotation saved in the page, which showed pages turned
  compared with the exported file.
- Fixed images whose extension does not match their content: they now open in Create a PDF and
  front/back documents, and batch compression names the output after the real format.
- Fixed batch compression rejecting a whole selection when one file could not be used; that file
  is now skipped with a warning.
- Fixed batch compression showing untranslated technical text for a failed file; each failure now
  has a reason in the app language.
- Fixed the file size in the password dialog ignoring the app language.
- Fixed saving over an existing file on Windows deleting it before the new file was in place; the
  file is now replaced in one step.
- Fixed batch compression creating files that only their owner could read on macOS and Linux; they
  now get the same permissions as every other file Fyler saves.
- Fixed batch compression showing a 100% saving for a file it skipped or could not compress, and
  counting that file's size in the total; the total now compares only the files it wrote.

## 2.0.0 - 2026-08-28

### Added

- Added a task-oriented home screen for choosing a document workflow.
- Added a front/back document workflow that arranges two images or PDF pages on one A4 page and
  exports PDF or JPEG.
- Added batch compression for PDFs and supported image formats, including shared presets,
  per-file results, and incremental progress.
- Added an always-on-top control for active workflows.
- Added SHA-256 checksums to published release assets.

### Improved

- Reorganized the frontend and Rust backend into explicit workflow, capability, infrastructure,
  and shared boundaries.
- Improved PDF-page preparation, batch source loading, and image preview performance.
- Unified compression controls and workflow headers across document tasks.

### Fixed

- Prevented image compression from replacing a source-format file with a larger result.
- Improved batch progress reporting and result rendering.
- Limited the front/back swap action to compositions where it changes the result.

## 1.2.0 - 2026-08-22

### Added

- Added progress feedback while importing files.

### Improved

- Migrated final-document drag and drop to Motion for smoother page reordering.
- Added screen-reader announcements after drag-and-drop reordering.
- Updated frontend, PDF, build-tooling, and Rust dependencies.

### Fixed

- Made image inclusion reversible without removing loaded source files.

## 1.1.0 - 2026-06-29

### Added

- Support for importing password-protected PDF files.
- Single-instance behavior for the desktop app.

### Improved

- Faster and more reliable preview caching.
- Improved image preview pipeline.
- Updated PDF, image, frontend, and Tauri-related dependencies.

### Fixed

- Fixed PDF preview issues.
- Fixed image picker thumbnail controls.
- Fixed release and CI workflow issues.

## 1.0.0 - 2026-05-02

Initial public release of Fyler.

### Added

- Combine PDF files and image files into a single PDF.
- Select full PDFs or specific page ranges before export.
- Reorder the final document with drag and drop.
- Rotate PDF pages and image pages without modifying the source files.
- Preview selected pages and images before exporting.
- Optional output optimization with JPEG compression and layout-aware downscaling.
- Light and dark themes with selectable accent colors.
- Release packages for macOS, Windows, and Linux, including a Windows standalone executable.
