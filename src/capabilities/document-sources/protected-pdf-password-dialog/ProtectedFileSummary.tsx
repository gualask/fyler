import { IconFileTypePdf } from '@tabler/icons-react';

import { useTranslation } from '@/shared/i18n';
import { formatByteSize } from '@/shared/ui/format/byte-size';
import type { PasswordProtectedFile } from '../source.types';

export function ProtectedFileSummary({ file }: { file: PasswordProtectedFile }) {
    const { locale } = useTranslation();
    return (
        <div className="flex min-w-0 items-center gap-3 rounded-xl border border-ui-border bg-ui-bg/60 p-3">
            <IconFileTypePdf className="h-5 w-5 shrink-0 text-ui-kind-pdf" />
            <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-semibold text-ui-text">{file.name}</p>
                <p className="mt-0.5 text-xs text-ui-text-muted">
                    {formatByteSize(file.byteSize, locale)}
                </p>
            </div>
        </div>
    );
}
