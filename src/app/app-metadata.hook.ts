import { useEffect, useState } from 'react';

import { useSupportPort } from '@/modules/support/support.port';
import type { AppMetadata } from '@/shared/diagnostics';

const FALLBACK_APP_METADATA: AppMetadata = {
    appName: 'Fyler',
    version: 'unknown',
    identifier: 'unknown',
    platform: 'unknown',
    arch: 'unknown',
};

/** What the running build says about itself: the Settings menu and bug reports show it. */
export function useAppMetadata(): AppMetadata {
    const { getAppMetadata } = useSupportPort();
    const [appMetadata, setAppMetadata] = useState(FALLBACK_APP_METADATA);

    useEffect(() => {
        void getAppMetadata()
            .then(setAppMetadata)
            .catch(() => {
                // Keep fallback metadata in dev or non-Tauri env.
            });
    }, [getAppMetadata]);

    return appMetadata;
}
