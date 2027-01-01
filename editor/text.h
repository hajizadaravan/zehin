// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "zehin.h"
#include <QByteArray>
#include <QString>

inline ZText view(const QByteArray &s)
{
    return { reinterpret_cast<const uint8_t *>(s.constData()), size_t(s.size()) };
}

inline QString copyText(ZText s)
{
    // Qt takes this sign at the beginning for a mark of the encoding and drops
    // it. Here it is a letter like any other, in a line and in a file name.
    static constexpr QByteArrayView sign("\xEF\xBB\xBF");
    QByteArrayView bytes(s.ptr, qsizetype(s.len));
    QString text;
    while (bytes.startsWith(sign)) {
        text += QChar(QChar::ByteOrderMark);
        bytes = bytes.sliced(sign.size());
    }
    return text.isEmpty() ? QString::fromUtf8(bytes) : text + QString::fromUtf8(bytes);
}
