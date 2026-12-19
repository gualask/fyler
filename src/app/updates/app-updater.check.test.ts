import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { AvailableUpdate } from '@/infrastructure/platform/updater';
import { runUpdateCheck } from './app-updater.check';
import type { AppUpdaterAction } from './app-updater.reducer';

const UPDATE: AvailableUpdate = {
    version: '1.2.3',
    downloadAndInstall: async () => undefined,
};

async function outcomeOf(checkForUpdate: () => Promise<AvailableUpdate | null>) {
    const actions: AppUpdaterAction[] = [];
    const recorded: unknown[] = [];

    await runUpdateCheck({
        loadUpdater: async () => ({ checkForUpdate }),
        dispatch: (action) => actions.push(action),
        record: (entry) => recorded.push(entry),
    });

    return { actions, recorded };
}

test('reports an available update', async () => {
    assert.deepEqual(await outcomeOf(async () => UPDATE), {
        actions: [{ type: 'check-started' }, { type: 'update-found', update: UPDATE }],
        recorded: [],
    });
});

test('tells an app that is up to date from a check that failed', async () => {
    assert.deepEqual(await outcomeOf(async () => null), {
        actions: [{ type: 'check-started' }, { type: 'no-update-found' }],
        recorded: [],
    });

    const failed = await outcomeOf(async () => {
        throw new Error('Network unavailable');
    });
    assert.deepEqual(failed, {
        actions: [{ type: 'check-started' }, { type: 'check-failed' }],
        recorded: [
            {
                category: 'update',
                severity: 'warn',
                message: 'Update check failed: Network unavailable',
            },
        ],
    });
});
