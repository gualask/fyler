<p align="center">
  <img src="docs/assets/fyler-hero.png" alt="Fyler" width="620" />
</p>

<p align="center">
  <strong>Local desktop tools for everyday PDF and image work.</strong><br />
  Create documents, arrange front-and-back cards, and compress files without uploading them.
</p>

<p align="center">
  <a href="https://github.com/gualask/fyler/releases/latest"><img src="https://img.shields.io/github/v/release/gualask/fyler?style=flat-square&logo=github&label=download&color=2563EB" alt="Download latest release" /></a>
  <a href="https://github.com/gualask/fyler/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/gualask/fyler/ci.yml?style=flat-square&logo=githubactions&logoColor=white&label=CI" alt="CI status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/gualask/fyler?style=flat-square&label=license&color=2563EB" alt="License" /></a>
</p>

Fyler is a focused desktop app for working with local PDFs and images. It provides three guided
workflows instead of a full document editor, so common tasks stay predictable.

<p align="center">
  <img src="docs/assets/fyler-workflows.png" alt="Fyler task home with Create a PDF, Front/back documents, and Compress files workflows" width="900" />
</p>

## Download

Get the file for your system from the
[latest release](https://github.com/gualask/fyler/releases/latest):

| System | File |
| --- | --- |
| macOS, Apple Silicon | `Fyler_aarch64.app.tar.gz` |
| macOS, Intel | `Fyler_x64.app.tar.gz` |
| Windows | `Fyler_<version>_x64-setup.exe` |
| Windows, without installing | `Fyler_<version>_windows_standalone.exe` |
| Debian, Ubuntu | `Fyler_<version>_amd64.deb` |
| Fedora, openSUSE | `Fyler-<version>-1.x86_64.rpm` |
| Other Linux distributions | `Fyler_<version>_amd64.AppImage` |

Fyler is not signed with an Apple or Microsoft certificate, so the system warns you the first time
you open it:

- **macOS** — open the downloaded archive, move Fyler to Applications, and open it once. When macOS
  blocks it, go to **System Settings → Privacy & Security** and choose **Open Anyway**.
- **Windows** — when Microsoft Defender SmartScreen appears, choose **More info → Run anyway**.

Download Fyler only from the official releases. `SHA256SUMS.txt`, attached to each one, lets you
verify the integrity of a file.

## What you can do

### Create a PDF

- Combine PDFs and images into one document.
- Import password-protected PDFs by entering their password locally.
- Select full PDFs or exact page ranges such as `1-3,5,8`.
- Reorder, rotate, preview, and remove pages without changing the source files.
- Choose an optimization preset and a JPEG quality before export.

<p align="center">
  <img src="docs/assets/fyler-create-pdf.gif" alt="Adding a PDF and an image, choosing pages 1-2 and 4, dragging a page to the top, and exporting the document" width="900" />
</p>

### Arrange front-and-back documents

- Place the front and back of an ID card, driver's license, or similar document on one A4 page.
- Use images or one selected page from a PDF for each side.
- Switch between portrait and landscape layouts, rotate sources, and preview the final placement.
- Export the result as PDF or JPEG.

<p align="center">
  <img src="docs/assets/fyler-front-back.gif" alt="Adding the front and back of a sample card, rotating the back, switching the page layout, and exporting the A4 page" width="900" />
</p>

### Compress files in a batch

- Compress multiple PDFs and images in one run while keeping one output per source file.
- Use shared `Light`, `Balanced`, or `Compact` presets.
- Keep an image's supported source format or convert it to JPEG.
- Review progress, per-file results, skipped inputs, and size savings.

<p align="center">
  <img src="docs/assets/fyler-compress-files.gif" alt="Adding a PDF and four images, choosing a destination folder, and compressing them from 6.4 MB to 2.7 MB" width="900" />
</p>

Fyler is available in English and Italian, with light and dark themes and three accent colors.

## Supported files

The PDF creation and front/back workflows accept PDF, PNG, JPEG, GIF, TIFF, WebP, BMP, ICO, TGA,
and QOI files. An animated image gives its first picture; a TIFF with several pages is not imported.

Batch compression supports PDF, JPEG, PNG, WebP, and BMP. PDFs that need a password, digitally
signed PDFs, animated images, and PDFs over 512 MB are marked as skipped as soon as you add them, with
the reason. A PDF that opens without a password but restricts printing or copying is compressed and
keeps its restrictions.

## Privacy

Document processing happens on your device. Fyler does not upload your files to a Fyler service.
Release builds check GitHub Releases for updates when the app starts and when you choose
**Settings → Check for updates**. The in-app support flow opens GitHub only when you ask it to. See
the [privacy notes](PRIVACY.md) for details.

<details>
<summary>Build from source</summary>

See [Contributing](CONTRIBUTING.md) for platform prerequisites and the complete verification
workflow. After installing the prerequisites:

```bash
corepack enable
pnpm install
pnpm tauri:dev
```

Build a production desktop bundle with:

```bash
pnpm tauri:build
```

On Windows, build the standalone executable with:

```bash
pnpm tauri:build:standalone
```

The standalone output uses `src-tauri/target/standalone` and disables the updater: its Settings menu
links to the latest release instead.

</details>

## Documentation

For users:

- [Changelog](CHANGELOG.md)
- [Privacy](PRIVACY.md)
- [Security policy](SECURITY.md)

For contributors, start with [Contributing](CONTRIBUTING.md), then use the
[technical documentation](docs/) for architecture, testing, design, performance, and releases.

## Support

Use **Settings → Report a bug** in Fyler to review, copy, or save diagnostics before opening an
issue on [GitHub](https://github.com/gualask/fyler/issues).

## License

[MIT](LICENSE)
