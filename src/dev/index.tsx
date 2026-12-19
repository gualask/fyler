import type { ReactNode } from 'react';

import { AppProviders } from '@/app/providers';
import { NORMAL_APP_WINDOW_MIN_SIZE } from '@/capabilities/application-window';

import type { RuntimePorts } from '@/infrastructure/platform/runtime';
import { browserRuntimePorts } from './browser-runtime-ports';
import { DevIndexPage } from './dev-mode/DevIndexPage';
import { DevModeShell } from './dev-mode/DevModeShell';
import { DEV_FIXTURE_INDEX_KEY, getDevFixtureHref, getDevFixtureKey } from './dev-mode/dev-mode';
import { UnknownFixturePage } from './dev-mode/UnknownFixturePage';
import type { DevFixtureContract } from './fixture-contract';
import { DEV_FIXTURES, type DevFixtureEntry, INDEX_CONTRACT } from './fixture-registry';

function fixtureContract(fixture: DevFixtureEntry): DevFixtureContract {
    const { key, title, description, kind, assertions, limitations, variants } = fixture;
    return { key, title, description, kind, assertions, limitations, variants };
}

function unknownFixtureContract(key: string): DevFixtureContract {
    return {
        key,
        title: 'Unknown fixture',
        description: 'The requested fixture is not registered.',
        kind: 'component',
        assertions: ['The unknown-fixture fallback is visible.'],
        limitations: ['No verification surface exists for this key.'],
        variants: [{ label: 'Fixture index', href: getDevFixtureHref(DEV_FIXTURE_INDEX_KEY) }],
    };
}

function resolveDevPage(key: string | null): {
    page: ReactNode;
    contract: DevFixtureContract;
    runtime?: RuntimePorts;
} {
    if (!key || key === DEV_FIXTURE_INDEX_KEY) {
        return { page: <DevIndexPage />, contract: INDEX_CONTRACT };
    }

    const fixture = DEV_FIXTURES.find((entry) => entry.key === key);
    if (!fixture) {
        return {
            page: <UnknownFixturePage fixtureKey={key} />,
            contract: unknownFixtureContract(key),
        };
    }

    return {
        page: <fixture.Component />,
        contract: fixtureContract(fixture),
        runtime: fixture.runtime,
    };
}

export function DevModePage() {
    const { page, contract, runtime } = resolveDevPage(getDevFixtureKey(window.location.search));

    return (
        <AppProviders runtime={runtime ?? browserRuntimePorts}>
            <DevModeShell
                minWidth={NORMAL_APP_WINDOW_MIN_SIZE.width}
                minHeight={NORMAL_APP_WINDOW_MIN_SIZE.height}
                contract={contract}
            >
                {page}
            </DevModeShell>
        </AppProviders>
    );
}
