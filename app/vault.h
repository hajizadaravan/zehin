// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "text.h"
#include <QDir>

inline QString relativePath(ZText s)
{
    return QDir::fromNativeSeparators(copyText(s));
}

inline QString parentOf(const QString &path)
{
    return path.contains('/') ? path.left(path.lastIndexOf('/')) : QString();
}

inline bool under(const QString &path, const QString &prefix)
{
    return path == prefix || path.startsWith(prefix + '/');
}
