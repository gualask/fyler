# Architecture

Fyler is a Tauri 2 desktop app with a React/Vite frontend in `src/` and a Rust backend in
`src-tauri/`. The repository is a pragmatic modular monolith: workflows own their state and
contracts, capabilities stay workflow-neutral, and runtime adapters stay at the infrastructure
boundary.

## Frontend

### Directory map

- `src/app/` — composition root, providers, app shell, global notifications, overlays, settings,
  updates, and error handling.
- `src/modules/` — workflow-owned model, application orchestration, state, wire requests, and UI.
- `src/capabilities/` — workflow-neutral source, preview, and PDF-optimization contracts.
- `src/infrastructure/` — Tauri, PDF.js, persistence, window, support, source, preview, and other
  runtime adapters.
- `src/shared/` — stable primitives only: UI, i18n, preferences, diagnostics, errors, and small
  value objects.

### Reached ownership

- `src/modules/merge/` owns the merge workspace, source-session state, page selection, edits,
  optimization settings, preview, export UI, and tutorial.
- `src/modules/task-home/` owns the task-oriented product entry.
- `src/modules/page-composition/` owns the front/back model, source lifecycle orchestration,
  PDF-page raster policy, preview/export requests, and guided workflow UI.
- `src/modules/batch-compression/` owns source selection and inspection state, per-file run state,
  compression settings, result summaries, and the batch workflow UI.
- `src/modules/support/` owns support and diagnostics UX.
- `src/capabilities/document-sources/` owns source lifecycle contracts and the protected-PDF
  password dialog, with its reading of a failed unlock, that merge and page composition share.
- `src/capabilities/document-preview/` owns image-preview contracts and query consumers.
- `src/capabilities/application-window/` owns workflow-neutral window sizing and constraint
  operations. The app shell applies the size and minimum-size profile for the active operation and
  owns the workflow-scoped always-on-top toggle; workflows receive only its rendered control, and
  returning home clears it.
- `src/capabilities/compression-profiles/` owns the shared compression preset vocabulary used by
  merge, page composition, and batch compression.
- `src/shared/contracts/operation-progress.ts` owns the versioned cross-workflow progress envelope
  and runtime guards.
- `src/shared/contracts/workflow-diagnostics.ts` owns the session snapshot a workflow publishes for
  a support report. Each workflow builds its own; the app shell passes on only the snapshot of the
  workflow that is open.
- `src/infrastructure/pdfjs/` owns PDF.js loading, rendering, and cache lifetime.
- `src/infrastructure/platform/` owns native commands, focused port implementations, preferences,
  updater, and native event subscriptions.

`AppContent` navigates between the task home and one active workflow. It mounts no workflow state
itself. Each workflow owns its providers and releases its sources when the user returns home;
editable work requires discard confirmation, and in batch compression so do files still to compress.

### Dependency rules

- `app` composes providers and workflows but owns no workflow state.
- `modules` do not import `app` or another workflow module. They may consume capabilities, shared
  primitives, and focused infrastructure ports/hooks needed by the workflow.
- `capabilities` may depend on shared primitives or another capability contract, but never on a
  workflow or runtime adapter.
- `infrastructure` implements focused ports and may depend on capabilities, shared primitives, and
  the port types owned by consuming modules; it does not depend on `app`.
- `shared` depends only on other stable shared primitives.
- Direct `@tauri-apps/*` imports live only under `src/infrastructure/`.
- Legacy `src/features/` and `src/infra/` paths are removed. `pnpm boundaries:check` enforces these
  rules, rejects cross-workflow imports, rejects direct Tauri imports outside infrastructure, and
  fails if a legacy path returns.

### Workspace state

The merge session uses a scoped Zustand vanilla store created by `useWorkspace` and provided only
inside `MergeWorkflow`. It owns imported files and edits, selected PDF pages, included image pages,
final-page order, and selection/focus signals. It does not own I/O side effects.

Import dialogs, protected-PDF resolution, source release, PDF preview requests, and cache cleanup
remain in application hooks or infrastructure modules. TanStack Query owns request-like image and
PDF render caches, including `blob:` URL cleanup; the PDF.js provider owns document loading tasks,
passwords, and explicit source-release cleanup.

Page composition uses an independent reducer and a workflow-scoped PDF.js cache. Confirmed PDF
pages are rendered once as 300-effective-DPI JPEG sources and registered with the backend. The
frontend presents backend layout geometry, keeps contain fit fixed, and applies one shared basic
compression preset to both regions at export.

## Backend

### Entrypoints and wiring

- `src-tauri/src/main.rs` calls `fyler_lib::run()`.
- `src-tauri/src/bootstrap/` registers plugins, managed state, and the Tauri commands of every
  module.

### Groups and layers

`src-tauri/src/` has three groups: `bootstrap/`, `modules/` and `shared/`. `modules/` holds one
module per capability, and `shared/` holds what more than one module uses.

Every module has the same three layers, each a file or a folder by its size:

- `application` holds the wire contracts, the logic, and the ports the logic needs.
- `infrastructure` implements those ports against the filesystem and other systems.
- `interfaces` holds the Tauri commands: they validate inbound payloads and authorization,
  delegate to the application layer, and translate errors.

### Modules

- `modules/sources/` owns the registry of imported sources and their lifecycle: import, unlock,
  preview bytes, and release. It reads a path once: an import that asks for it again gets the ID of
  the source, which page composition uses again and merge ignores. Another workflow adds a source it
  generated through `register_generated_source`, and the registry deletes that file on release.
- `modules/merge/` owns merge wire contracts, export orchestration, source caching, and merge
  phase ranges.
- `modules/page_composition/` owns the fixed A4 layout contract, authoritative preview geometry,
  validation, export orchestration, and page-composition phases. It registers a confirmed
  PDF-page raster as a generated source.
- `modules/batch_compression/` owns what is read when a file is selected and why it is refused, batch
  planning, collision-safe output naming, run/session idempotency, per-file results, and the
  compression of one standalone PDF or image. The image formats it takes and its source size limits
  are written once in its application layer.
- `modules/settings/` owns settings payload sanitization and its persistence port.
- `modules/support/` owns support policy, diagnostics metadata, its text-writer port, and the
  addresses of the GitHub pages Fyler opens. The frontend names the page, never an address.

### Shared

- `shared/pdf/` contains workflow-neutral composition, image embedding, metadata, and
  optimization. It also owns how a PDF that needs a password (`metadata.rs`) or that is digitally
  signed (`signature.rs`) is recognized, and the resolution of a drawn image with the rule on when it
  is reduced (`resolution.rs`). Its `QuarterTurn` is the one rotation value every workflow reads from
  the wire.
- `shared/raster_compression/` owns source inspection, raster decode and the memory budget it runs
  within, color profiles, compression profiles, image previews, and the file encoders.
- `shared/filesystem/` owns output-path authorization and `write_through_sibling`, the one way a
  file reaches its destination: it is written whole into a temporary file in the same directory,
  which takes the destination in a single step on every platform. `file_name` gives the name of a
  file as text, also when it is not valid Unicode.
- `shared/error/` and `shared/operation_progress.rs` contain the stable errors and the
  cross-workflow operation-progress envelope.

### Dependency rules

- `bootstrap` uses the modules and `shared`. Modules use `shared`. `shared` uses no module.
- `merge`, `page_composition` and `batch_compression` use `sources`, through what it exposes and
  never through its `application` or `infrastructure`. No other module uses another.
- Inside a module the layers point inward: `application` uses neither `infrastructure` nor
  `interfaces`, and `infrastructure` does not use `interfaces`.
- `pnpm boundaries:check` enforces these rules (`scripts/check-backend-boundaries.mjs`). It also
  fails on a top-level folder outside the three groups and on a file of a module outside its
  layers and tests.

### Progress contract

Workflow export emits the versioned `operation-progress` event. A merge payload is:

```json
{
  "version": 1,
  "operation": "merge",
  "phase": "merging-pages",
  "percentage": 0
}
```

The owning Rust module defines its operation name and its phase vocabulary. Merge uses
`preparing-documents`, `merging-pages`, `optimizing-images`, and `saving`; page composition uses
`validating`, `composing`, and `saving`. The module's `interfaces` layer owns event transport. The
frontend validates version, operation, phase, and the `0..100` integer range before mapping the
payload to localized progress UI. File-import progress remains a separate `import-progress` payload
because it reports completed files rather than an operation phase.

Batch compression reports one versioned `batch-compression-file-completed` event after each source
finishes. Its payload contains the complete per-file result, allowing the frontend to update the
running count and result row without waiting for the whole parallel batch. This stays separate from
`operation-progress` because batch work has independent outcomes rather than one shared phase.

### Boundary verification

Run `pnpm boundaries:check` for the lightweight static boundary audit of the frontend and the
backend. The normal CI sequence also runs it before lint, i18n, typecheck, frontend tests/build,
and Rust format, clippy, and test checks.
