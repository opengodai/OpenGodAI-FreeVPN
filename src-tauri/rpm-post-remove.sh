#!/bin/sh
# RPM leaves implicit resource directories behind. Ignore upgrades, symlinks
# and nonempty directories. Never remove individual files or user data here.
[ "$1" = 0 ] || exit 0
base='/usr/lib/OpenGodAI FreeVPN'
[ -d "$base" ] && [ ! -L "$base" ] || exit 0
if [ ! -L "$base/legal" ]; then
    if [ ! -L "$base/legal/notices" ]; then
        rmdir "$base/legal/notices/signing" 2>/dev/null || :
    fi
    rmdir "$base/legal/native" "$base/legal/templates" "$base/legal/notices" "$base/legal" 2>/dev/null || :
fi
rmdir "$base/xray" "$base" 2>/dev/null || :
exit 0
