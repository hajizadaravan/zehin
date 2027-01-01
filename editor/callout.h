// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "editorstyle.h"
#include <QImage>

// How a quote that starts with `[!note]` looks.
struct Callout {
    QString name;
    QColor color;
    const char *icon;
};
Callout callout(uint8_t kind, const EditorStyle &style);

// The outlines are drawn on a square of 18.
QImage drawIcon(const char *outlines, QColor color, int size);
extern const char *const chevronDown, *const chevronRight;
