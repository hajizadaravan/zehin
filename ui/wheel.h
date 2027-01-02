// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "../editor/wheelmotion.h"
#include <QQuickItem>
#include <QWheelEvent>

class Wheel : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QQuickItem *view WRITE setView READ view REQUIRED)
    Q_PROPERTY(double line MEMBER line REQUIRED)
    Q_PROPERTY(double speed MEMBER speed REQUIRED)
    Q_PROPERTY(int duration MEMBER duration NOTIFY durationChanged REQUIRED)
    Q_PROPERTY(bool horizontal MEMBER horizontal)

public:
    Wheel()
    {
        connect(this, &Wheel::durationChanged, &motion, &WheelMotion::stop);
    }
    QQuickItem *view() const { return item; }
    void setView(QQuickItem *target)
    {
        motion.stop();
        if (item) {
            item->removeEventFilter(this);
            disconnect(item, nullptr, this, nullptr);
        }
        item = target;
        if (item) {
            item->installEventFilter(this);
            connect(item, SIGNAL(contentYChanged()), this, SLOT(interrupt()));
            connect(item, SIGNAL(contentXChanged()), this, SLOT(interrupt()));
            connect(item, &QQuickItem::visibleChanged, &motion, &WheelMotion::stop);
        }
    }

signals:
    void durationChanged();

private slots:
    void interrupt() { motion.interrupt(); }

private:
    bool eventFilter(QObject *, QEvent *event) override
    {
        if (event->type() != QEvent::Wheel)
            return false;
        auto *wheel = static_cast<QWheelEvent *>(event);
        const auto pixels = fingerPixels(*wheel);
        if (!pixels.isNull()) {
            motion.stop();
            // A touchpad keeps Qt's native flicking and momentum. Only tabs
            // also accept a vertical gesture to move horizontally.
            if (!horizontal || pixels.x())
                return false;
        }
        const auto angle = wheel->angleDelta();
        const int units = horizontal && angle.x() ? angle.x() : angle.y();
        if (pixels.isNull() && !units)
            return false;
        const auto *position = horizontal ? "contentX" : "contentY";
        const double from = item->property(position).toDouble();
        const double origin = item->property(horizontal ? "originX" : "originY").toDouble();
        const double length = item->property(horizontal ? "contentWidth" : "contentHeight").toDouble();
        const double room = length - (horizontal ? item->width() : item->height());
        if (room <= 0)
            return false;
        const double delta = pixels.isNull() ? -units * line * speed / 24. : -pixels.y();
        motion.move(item->window(), pixels.isNull() ? duration : 0, 0, delta, origin - from,
            origin + room - from, [this, position](double step) {
                if (item)
                    item->setProperty(position, item->property(position).toDouble() + step);
            });
        wheel->accept();
        return true;
    }

    QPointer<QQuickItem> item;
    WheelMotion motion;
    double line = 0, speed = 1;
    int duration = 0;
    bool horizontal = false;
};
