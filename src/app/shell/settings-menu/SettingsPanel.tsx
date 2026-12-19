import type { ReactNode } from 'react';

import { useTranslation } from '@/shared/i18n';
import type { AccentColor } from '@/shared/preferences';
import { ToggleGroup } from '@/shared/ui';

import { AppVersionSection, type AppVersionSectionProps } from './AppVersionSection';
import { menuInlineLabelClass, menuInlineRowClass, menuItemClass } from './menu.styles';
import {
    accentOptions,
    languageOptions,
    type ThemeValue,
    themeOptions,
} from './settings-menu-options';

export interface SettingsPanelProps extends AppVersionSectionProps {
    panelId: string;
    isDark: boolean;
    accent: AccentColor;
    onToggleTheme: () => void;
    onSetAccent: (accent: AccentColor) => void;
    onReportBug: () => void;
}

function SettingsRow({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div className={menuInlineRowClass}>
            <p className={menuInlineLabelClass}>{label}</p>
            {children}
        </div>
    );
}

function LanguageRow() {
    const { locale, setLocale, t } = useTranslation();
    return (
        <SettingsRow label={t('header.language')}>
            <ToggleGroup
                className="w-24 shrink-0"
                options={languageOptions(t)}
                value={locale}
                onChange={setLocale}
            />
        </SettingsRow>
    );
}

function ThemeRow({ isDark, onToggleTheme }: Pick<SettingsPanelProps, 'isDark' | 'onToggleTheme'>) {
    const { t } = useTranslation();
    const theme: ThemeValue = isDark ? 'dark' : 'light';
    return (
        <SettingsRow label={t('header.theme')}>
            <ToggleGroup
                className="w-24 shrink-0"
                options={themeOptions(t)}
                value={theme}
                onChange={(value) => {
                    if (value !== theme) onToggleTheme();
                }}
            />
        </SettingsRow>
    );
}

function AccentRow({ accent, onSetAccent }: Pick<SettingsPanelProps, 'accent' | 'onSetAccent'>) {
    const { t } = useTranslation();
    return (
        <SettingsRow label={t('header.color')}>
            <ToggleGroup
                className="shrink-0"
                options={accentOptions(t)}
                variant="swatch"
                value={accent}
                onChange={onSetAccent}
            />
        </SettingsRow>
    );
}

export function SettingsPanel({
    panelId,
    isDark,
    accent,
    onToggleTheme,
    onSetAccent,
    onReportBug,
    appVersion,
    updates,
}: SettingsPanelProps) {
    const { t } = useTranslation();
    return (
        <fieldset
            id={panelId}
            className="absolute left-0 top-[calc(100%+0.5rem)] z-50 min-w-[15rem] rounded-xl border border-ui-border bg-ui-surface p-1.5 shadow-lg"
        >
            <legend className="sr-only">{t('header.settings')}</legend>
            <LanguageRow />
            <ThemeRow isDark={isDark} onToggleTheme={onToggleTheme} />
            <AccentRow accent={accent} onSetAccent={onSetAccent} />

            <div className="my-1 h-px bg-ui-border" />

            <button type="button" className={menuItemClass} onClick={onReportBug}>
                {t('support.reportBug')}
            </button>

            <div className="my-1 h-px bg-ui-border" />

            <AppVersionSection appVersion={appVersion} updates={updates} />
        </fieldset>
    );
}
