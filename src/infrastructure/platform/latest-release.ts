import { invoke } from '@tauri-apps/api/core';

/** Opens the latest release in the browser: how a build without the updater gets a new version. */
export function openLatestRelease(): Promise<void> {
    return invoke('open_latest_release');
}
