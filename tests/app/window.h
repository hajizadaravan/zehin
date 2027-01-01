// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "fixture.h"
#include <QQmlApplicationEngine>
#include <QQuickWindow>

// Also finds what a list or a repeater has made.
inline QQuickItem *seek(QQuickItem *from, const QString &name)
{
    if (from->objectName() == name)
        return from;
    for (auto *child : from->childItems())
        if (auto *hit = seek(child, name))
            return hit;
    return nullptr;
}

struct Window
{
    QQmlApplicationEngine engine;
    QQuickWindow *frame;
    Workspace *workspace;
    Editor *editor;

    Window()
    {
        engine.loadFromModule("Zehin", "Main");
        if (engine.rootObjects().isEmpty())
            qFatal("The main window did not load");
        frame = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
        workspace = engine.singletonInstance<Workspace *>("Zehin.App", "Workspace");
        editor = frame->findChild<Editor *>("editor");
        if (!editor || !workspace)
            qFatal("Missing editor or workspace");
        frame->show();
        QTest::mouseMove(frame, QPoint(810, 24));
        QTest::qWait(30);
    }

    void type(const QString &text)
    {
        editor->forceActiveFocus();
        QInputMethodEvent event;
        event.setCommitString(text);
        QCoreApplication::sendEvent(editor, &event);
    }

    QObject *item(const char *name)
    {
        auto *object = frame->findChild<QObject *>(QString::fromLatin1(name));
        if (!object)
            qFatal("Missing %s", name);
        return object;
    }

    // Pictures by day and by night, if ZEHIN_PICTURES says where to put them.
    void picture(const QString &name)
    {
        const auto path = qEnvironmentVariable("ZEHIN_PICTURES");
        auto *style = engine.singletonInstance<QObject *>("Zehin", "Style");
        for (auto mode : {"day", "night"})
        {
            if (path.isEmpty())
                return;
            style->setProperty("theme", mode);
            QTest::qWait(65);
            const auto image = frame->grabWindow();
            QVERIFY(!image.isNull());
            QVERIFY(image.save(QString("%1/%2-%3-%4.png").arg(path, name, mode).arg(frame->width())));
        }
    }

    void pictures(const QString &name)
    {
        const auto before = frame->size();
        for (auto size : {QSize(1440, 900), QSize(1100, 700)})
        {
            frame->resize(size);
            QTest::mouseMove(frame, QPoint(size.width() / 2, size.height() - 8));
            picture(name);
        }
        frame->resize(before);
        QTest::mouseMove(frame, QPoint(before.width() / 2, before.height() - 8));
    }
};

// The strip leaves the place, folds and arrives at the menu, without a gap on either side.
inline void hangsTogether(Window &win, QObject *menu)
{
    QVERIFY(menu->property("visible").toBool());
    auto *place = menu->property("held").value<QQuickItem *>();
    QVERIFY(place);
    auto *sheet = menu->property("contentItem").value<QQuickItem *>()->parentItem();
    const auto box = sheet->mapRectToScene(QRectF(QPointF(), sheet->size()));
    auto from = place->mapRectToScene(QRectF(QPointF(), place->size()));
    for (auto *p = place->parentItem(); p; p = p->parentItem())
        if (p->clip())
            from &= p->mapRectToScene(QRectF(QPointF(), p->size()));
    const QRectF window(QPointF(), win.frame->size());
    QVERIFY2(window.adjusted(7, 7, -7, -7).contains(box), qPrintable(menu->objectName()));
    const bool over = menu->property("over").toBool();
    QCOMPARE(over ? from.top() - box.bottom() : box.top() - from.bottom(), 10.);
    const auto from0 = box.left() + menu->property("from0").toDouble();
    const auto from1 = box.left() + menu->property("from1").toDouble();
    const auto lean = menu->property("lean").toDouble();
    QVERIFY(from1 - from0 >= 20);
    QVERIFY(from0 >= from.left() - 1 && from1 <= from.right() + 1);
    QVERIFY(from0 + lean >= box.left() && from1 + lean <= box.right());
}

inline void fillFolder(Folder &f)
{
    f.base = "Cinema/";
    f.write(
        "Site/Ticket sales.md",
        "A visitor picks a seat online and skips the queue. The website and the box office must show "
        "**the same auditorium**.\n## Auditorium\nThe seating chart comes from the floor plan. There "
        "are 96 seats in eight rows of twelve.\n## Prices\n| Screening | Adult | Student |\n| --- | "
        "---: | ---: |\n| Before 17:00 | 6 ₼ | 4 ₼ |\n| Evening | 9 ₼ | 6 ₼ |\n| Weekend | 10 ₼ | 7 ₼ "
        "|\n## Before opening\n- [x] Check the seating chart on a phone\n- [x] Connect both tills to "
        "the same database\n- [ ] Print the programme for Saturday\n");
    for (auto path : {"Site/Payments.md", "Site/Payment test.md", "Site/Seat selection.md",
                      "Site/Refund policy.md", "Auditorium/Floor plan.md", "Auditorium/Projector.md",
                      "Auditorium/Sound system.md", "Auditorium/Repairs.md", "Programme/Friday.md",
                      "Programme/Saturday.md", "Box office/Opening.md", "Personal/Reading.md"})
        f.write(path, "A short note about the cinema.");
}

inline void openSample(Window &win, Folder &f)
{
    auto *w = win.workspace;
    // The sample is there at once. What a test does with it moves as it does in use.
    auto *style = win.engine.singletonInstance<QObject *>("Zehin", "Style");
    const auto animation = style->property("animation");
    style->setProperty("animation", "none");
    QVERIFY(w->openFolder(f.url()));
    QVERIFY(w->tabs()->open("Site/Ticket sales.md"));
    QVERIFY(w->tabs()->open("Programme/Friday.md"));
    QVERIFY(w->tabs()->open("Auditorium/Floor plan.md"));
    w->tabs()->setCurrent(0);
    w->tree()->restore({"Site", "Auditorium"});
    style->setProperty("animation", animation);
    QTest::mouseMove(win.frame, QPoint(810, 24));
    win.editor->forceActiveFocus();
}
