import type { UpdateControl } from '@/app/updates';
import { useTranslation } from '@/shared/i18n';
import { menuItemClass } from './menu.styles';

export interface AppVersionSectionProps {
    appVersion: string;
    updates: UpdateControl;
}

type Translate = ReturnType<typeof useTranslation>['t'];

function checkStatusLabel(
    { status, availableVersion }: Extract<UpdateControl, { kind: 'check' }>,
    t: Translate,
): string {
    switch (status) {
        case 'checking':
            return t('update.checking');
        case 'up-to-date':
            return t('update.upToDate');
        case 'available':
            return t('update.versionAvailable', { version: availableVersion ?? '' });
        case 'failed':
            return t('update.checkFailed');
    }
}

function UpdateButton({ updates }: { updates: UpdateControl }) {
    const { t } = useTranslation();

    if (updates.kind === 'download') {
        return (
            <button type="button" className={menuItemClass} onClick={updates.onDownload}>
                {t('update.downloadLatest')}
            </button>
        );
    }

    // `aria-disabled` and not `disabled`, which would drop the keyboard focus at every check.
    const checking = updates.status === 'checking';
    return (
        <button
            type="button"
            className={menuItemClass}
            aria-disabled={checking}
            onClick={checking ? undefined : updates.onCheck}
        >
            {t('update.check')}
        </button>
    );
}

export function AppVersionSection({ appVersion, updates }: AppVersionSectionProps) {
    const { t } = useTranslation();

    return (
        <>
            <UpdateButton updates={updates} />
            <div className="flex items-baseline justify-between gap-3 px-3 pb-1.5 pt-0.5 text-xs text-ui-text-muted">
                <span className="shrink-0 select-text">Fyler {appVersion}</span>
                {updates.kind === 'check' ? (
                    <span role="status">{checkStatusLabel(updates, t)}</span>
                ) : null}
            </div>
        </>
    );
}
