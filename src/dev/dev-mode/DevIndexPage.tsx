import { DEV_FIXTURES, type DevFixtureEntry } from '../fixture-registry';
import { DEV_RUNTIME_APP_KEY, getDevFixtureHref } from './dev-mode';

function FixtureEntry({ fixture }: { fixture: DevFixtureEntry }) {
    const variants =
        fixture.variants.length > 0
            ? fixture.variants
            : [{ label: 'Open', href: getDevFixtureHref(fixture.key) }];
    return (
        <li
            data-fixture-entry={fixture.key}
            className="flex flex-col gap-2 rounded-lg border border-ui-border bg-ui-surface-subtle px-3 py-2.5"
        >
            <div className="flex flex-col gap-1">
                <div className="flex items-baseline justify-between gap-4">
                    <span className="text-sm font-medium text-ui-text">{fixture.title}</span>
                    <span className="flex items-center gap-2">
                        <span className="rounded-full bg-ui-surface-hover px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-ui-text-muted">
                            {fixture.kind}
                        </span>
                        <code className="shrink-0 text-xs text-ui-text-muted">{fixture.key}</code>
                    </span>
                </div>
                <span className="text-xs leading-5 text-ui-text-secondary">
                    {fixture.description}
                </span>
            </div>
            <div className="flex flex-wrap gap-2">
                {variants.map((variant) => (
                    <a
                        key={variant.href}
                        href={variant.href}
                        className="rounded-md border border-ui-border bg-ui-surface px-2 py-1 text-xs font-medium text-ui-text-secondary hover:bg-ui-surface-hover hover:text-ui-text"
                    >
                        {variant.label}
                    </a>
                ))}
            </div>
        </li>
    );
}

export function DevIndexPage() {
    return (
        <div className="min-h-screen bg-ui-bg px-6 py-10 text-ui-text">
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
                <div className="space-y-2">
                    <p className="text-xs font-bold uppercase tracking-[0.2em] text-ui-text-muted">
                        Dev Fixtures
                    </p>
                    <h1 className="text-3xl font-semibold">Fixture index</h1>
                    <p className="max-w-2xl text-sm leading-6 text-ui-text-secondary">
                        Browser-safe verification surfaces for developers and LLM agents. Every
                        route publishes its contract through
                        <code className="mx-1 rounded bg-ui-accent-soft px-1.5 py-0.5 text-xs">
                            window.__FYLER_DEV_FIXTURE__
                        </code>
                        and marks the document as ready. Use
                        <code className="mx-1 rounded bg-ui-accent-soft px-1.5 py-0.5 text-xs">
                            {DEV_RUNTIME_APP_KEY}
                        </code>
                        for browser-safe integration, or the workflow routes for deterministic
                        checks.
                    </p>
                </div>

                <div className="rounded-2xl border border-ui-border bg-ui-surface p-5 shadow-sm">
                    <ul className="space-y-3">
                        {DEV_FIXTURES.map((fixture) => (
                            <FixtureEntry key={fixture.key} fixture={fixture} />
                        ))}
                    </ul>
                </div>

                <div className="text-sm text-ui-text-muted">
                    <a href="/" className="underline decoration-ui-border hover:text-ui-text">
                        Open normal app
                    </a>
                </div>
            </div>
        </div>
    );
}
