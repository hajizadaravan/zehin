// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QAccessibilityHints>
#include <QGuiApplication>
#include <QPointer>
#include <QQuickWindow>
#include <QScopedValueRollback>
#include <QStyleHints>
#include <QVariantAnimation>
#include <QWheelEvent>
#include <functional>

// The pixels a finger moved, or nothing for the wheel of a mouse. On Wayland a
// wheel reports pixels too, so only the source of the event tells them apart.
inline QPoint fingerPixels(const QWheelEvent &event)
{
    const bool wheel = event.source() == Qt::MouseEventNotSynthesized
        && event.phase() == Qt::NoScrollPhase && !event.angleDelta().isNull();
    return wheel ? QPoint() : event.pixelDelta();
}

// Travel is relative to the last frame. A new notch keeps untravelled distance
// in the same direction, but a reversal starts at what is on screen.
class WheelMotion : public QVariantAnimation
{
public:
    WheelMotion()
    {
        setStartValue(0.);
        setEndValue(1.);
        setEasingCurve(QEasingCurve::OutQuart);
        connect(this, &QVariantAnimation::valueChanged, this, [this](const QVariant &value) {
            if (state() != Running)
                return;
            const double next = distance * value.toDouble();
            const double delta = next - travelled;
            travelled = next;
            if (delta) {
                QScopedValueRollback guard(applying, true);
                step(delta);
            }
        });
        connect(this, &QVariantAnimation::stateChanged, this, [this](State state) {
            if (state == Stopped && window) {
                window->removeEventFilter(this);
                window = nullptr;
            }
        });
        connect(QGuiApplication::styleHints()->accessibility(),
            &QAccessibilityHints::motionPreferenceChanged, this, &WheelMotion::stop);
    }

    void interrupt()
    {
        if (!applying)
            stop();
    }

    void move(QQuickWindow *frame, int ms, int axis, double delta, double low, double high,
        std::function<void(double)> apply)
    {
        if (state() == Running && axis == previousAxis && delta * distance > 0)
            delta += distance - travelled;
        stop();
        delta = qBound(low, delta, high);
        if (!delta)
            return;
        if (!ms || !frame || QGuiApplication::styleHints()->accessibility()->motionPreference()
                == Qt::MotionPreference::ReducedMotion) {
            apply(delta);
            return;
        }
        window = frame;
        window->installEventFilter(this);
        previousAxis = axis;
        step = std::move(apply);
        distance = delta;
        travelled = 0;
        setDuration(ms);
        start();
        // Give feedback in the frame that received the event.
        setCurrentTime(qMin(ms, 4));
    }

private:
    bool eventFilter(QObject *, QEvent *event) override
    {
        switch (event->type()) {
        case QEvent::MouseButtonPress:
        case QEvent::MouseButtonDblClick:
        case QEvent::TouchBegin:
        case QEvent::TabletPress:
        case QEvent::KeyPress:
        case QEvent::InputMethod:
        case QEvent::WindowDeactivate:
            stop();
            break;
        default:
            break;
        }
        return false;
    }

    QPointer<QQuickWindow> window;
    std::function<void(double)> step;
    double distance = 0, travelled = 0;
    int previousAxis = 0;
    bool applying = false;
};
