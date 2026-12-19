import { useCallback, useId, useRef, useState } from 'react';
import { useTranslation } from '@/shared/i18n';
import { useDismissableMenu } from '@/shared/ui';
import { SettingsPanel, type SettingsPanelProps } from './SettingsPanel';
import { SettingsTrigger } from './SettingsTrigger';

export type AppSettingsMenuProps = Omit<SettingsPanelProps, 'panelId'>;

export function AppSettingsMenu({ onReportBug, ...panelProps }: AppSettingsMenuProps) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const rootRef = useRef<HTMLDivElement | null>(null);
    const triggerRef = useRef<HTMLButtonElement | null>(null);
    const panelId = useId();

    const closeMenu = useCallback(() => {
        setOpen(false);
    }, []);

    useDismissableMenu({
        open,
        rootRef,
        triggerRef,
        onClose: closeMenu,
    });

    return (
        <div ref={rootRef} className="relative">
            <SettingsTrigger
                open={open}
                panelId={panelId}
                triggerRef={triggerRef}
                label={t('header.settings')}
                onClick={() => setOpen((current) => !current)}
            />
            {open ? (
                <SettingsPanel
                    {...panelProps}
                    panelId={panelId}
                    onReportBug={() => {
                        onReportBug();
                        closeMenu();
                    }}
                />
            ) : null}
        </div>
    );
}
