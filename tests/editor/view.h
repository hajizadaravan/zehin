// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "fixture.h"
#include "editor.h"
#include <QQuickWindow>

struct View : Fixture {
    QQuickWindow window;
    Editor editor;
    explicit View(QByteArray bytes = { }, int width = 900, int height = 900)
        : Fixture(bytes)
        , editor(window.contentItem())
    {
        window.resize(width, height);
        editor.setSize(window.size());
        editor.setNote(note.get());
        window.show();
        editor.forceActiveFocus();
        QCoreApplication::processEvents();
        editor.ensurePolished();
    }
    void type(const char *text)
    {
        while (*text)
            QTest::keyClick(&window, *text++);
    }
    QString text() const
    {
        const int last = note->lineCount() - 1;
        return note->slice({ }, { size_t(last), size_t(note->line(last).size()) });
    }
    QImage frame()
    {
        editor.ensurePolished();
        return window.grabWindow();
    }
};
