// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QAbstractAnimation>
#include <QAccessibilityHints>
#include <QGuiApplication>
#include <QPointer>
#include <QQuickWindow>
#include <QScopedValueRollback>
#include <QStyleHints>
#include <QWheelEvent>
#include <cmath>
#include <functional>

// The pixels a finger moved, or nothing for the wheel of a mouse. On Wayland a
// wheel reports pixels too, so only the source of the event tells them apart.
inline QPoint fingerPixels(const QWheelEvent &event)
{
    const bool wheel = event.source() == Qt::MouseEventNotSynthesized
        && event.phase() == Qt::NoScrollPhase && !event.angleDelta().isNull();
    return wheel ? QPoint() : event.pixelDelta();
}

// The page follows the wheel like a weight on a damped spring. A new notch adds to
// the way that is left and keeps the speed, so a turning wheel gives one even
// movement. A turn in the other direction starts at what is on screen.
class WheelMotion : public QAbstractAnimation
{
public:
    WheelMotion()
    {
        connect(this, &QAbstractAnimation::stateChanged, this, [this](State state) {
            if (state == Stopped) {
                left = speed = 0;
                if (window)
                    window->removeEventFilter(this);
                window = nullptr;
            }
        });
        connect(QGuiApplication::styleHints()->accessibility(),
            &QAccessibilityHints::motionPreferenceChanged, this, &WheelMotion::stop);
    }

    // It runs until the page has arrived.
    int duration() const override { return -1; }

    void interrupt()
    {
        if (!applying)
            stop();
    }

    // ms is the time in which the page covers nearly all of the way.
    void move(QQuickWindow *frame, int ms, int axis, double delta, double low, double high,
        std::function<void(double)> apply)
    {
        const bool onward = state() == Running && axis == previousAxis && delta * left > 0;
        delta = qBound(low, onward ? left + delta : delta, high);
        if (!onward)
            stop();
        if (!delta)
            return;
        if (!ms || !frame || QGuiApplication::styleHints()->accessibility()->motionPreference()
                == Qt::MotionPreference::ReducedMotion) {
            stop();
            apply(delta);
            return;
        }
        step = std::move(apply);
        left = delta;
        pull = 5.6 / ms;
        if (onward)
            return;
        window = frame;
        window->installEventFilter(this);
        previousAxis = axis;
        before = 0;
        start();
        // Give feedback in the frame that received the event.
        advance(4);
    }

protected:
    void updateCurrentTime(int now) override
    {
        const int ms = now - before;
        before = now;
        if (ms > 0 && state() == Running)
            advance(ms);
    }

private:
    void advance(int ms)
    {
        const double push = speed + pull * left, fade = std::exp(-pull * ms);
        double rest = (left + push * ms) * fade;
        speed = (push - pull * (left + push * ms)) * fade;
        if (rest * left <= 0 || std::abs(rest) < .25)
            rest = 0;
        const double delta = left - rest;
        left = rest;
        {
            QScopedValueRollback guard(applying, true);
            step(delta);
        }
        if (!left)
            stop();
    }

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
    double left = 0, speed = 0, pull = 0;
    int previousAxis = 0, before = 0;
    bool applying = false;
};
