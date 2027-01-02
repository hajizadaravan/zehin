// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Opens a note in the real window and prints what the limits in AGENTS.md are checked against.
// The note is copied first, and settings, tabs and drafts go to a temporary folder.

#include "editor.h"
#include "settings.h"
#include <QWheelEvent>
#include "memory.h"
#include "tabs.h"
#include "workspace.h"
#include <QElapsedTimer>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QScreen>
#include <QTemporaryDir>
#include <QTimer>
#include <QUrl>
#include <atomic>
#include <chrono>
#include <ctime>
#include <mutex>
#ifdef Q_OS_LINUX
#include <unistd.h>
#endif

using Clock = std::chrono::steady_clock;

namespace
{
double ms(Clock::duration d)
{
    return std::chrono::duration<double, std::milli>(d).count();
}

// Work done by every thread of the app. Waiting for the screen does not count.
double work()
{
    return 1000.0 * std::clock() / CLOCKS_PER_SEC;
}

double sinceProcessStart()
{
#ifdef Q_OS_LINUX
    QFile stat("/proc/self/stat"), uptime("/proc/uptime");
    if (stat.open(QIODevice::ReadOnly) && uptime.open(QIODevice::ReadOnly))
    {
        const auto line = stat.readAll();
        const auto fields = line.mid(line.lastIndexOf(')') + 2).split(' ');
        const auto now = uptime.readAll().split(' ').first().toDouble();
        return 1000 * (now - fields.at(19).toDouble() / sysconf(_SC_CLK_TCK));
    }
#endif
    return -1;
}

double memory()
{
    QFile file("/proc/self/smaps_rollup");
    if (!file.open(QIODevice::ReadOnly))
        return -1;
    const auto lines = file.readAll().split('\n');
    for (const auto &line : lines)
        if (line.startsWith("Pss:"))
            return line.simplified().split(' ').at(1).toDouble() / 1024;
    return -1;
}

void wait(int time)
{
    QEventLoop loop;
    QTimer::singleShot(time, Qt::PreciseTimer, &loop, &QEventLoop::quit);
    loop.exec();
}

double round1(double value)
{
    return std::round(value * 10) / 10;
}

QJsonObject spread(QList<double> values)
{
    std::sort(values.begin(), values.end());
    if (values.isEmpty())
        return {};
    return {{"median", round1(values[values.size() / 2])},
            {"p95", round1(values[values.size() * 95 / 100])},
            {"max", round1(values.last())}};
}
} // namespace

int main(int argc, char *argv[])
{
    if (argc != 2 || !QFileInfo(argv[1]).isFile())
    {
        qCritical("Usage: zehin-bench <note.md>");
        return 2;
    }
    QTemporaryDir home, notes;
    for (auto name : {"XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_DATA_HOME"})
        qputenv(name, home.filePath(name).toUtf8());
    QFile::copy(argv[1], notes.filePath("Note.md"));

    returnLargeBlocks();
    QGuiApplication app(argc, argv);
    app.setApplicationName("zehin-bench");
    // The render thread writes here until the window is gone, so these have to outlive it.
    std::mutex lock;
    QList<Clock::time_point> shown;
    std::atomic<int> count = 0;
    QQmlApplicationEngine engine;
    engine.loadFromModule("Zehin", "Main");
    if (engine.rootObjects().isEmpty())
        return 1;
    auto *frame = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    auto *workspace = engine.singletonInstance<Workspace *>("Zehin.App", "Workspace");
    auto *editor = frame->findChild<Editor *>("editor");
    if (!workspace->openFolder(QUrl::fromLocalFile(notes.path())) ||
        !workspace->tabs()->open("Note.md"))
        return 1;

    QObject::connect(
        frame, &QQuickWindow::frameSwapped, frame,
        [&] {
            std::lock_guard guard(lock);
            shown += Clock::now();
            ++count;
        },
        Qt::DirectConnection);
    // Gives the time it took to show the next frame and the work that went into it.
    const auto next = [&](const std::function<void()> &change) {
        const int before = count;
        const auto start = Clock::now();
        const auto busy = work();
        change();
        while (count == before && ms(Clock::now() - start) < 2000)
            QCoreApplication::processEvents(QEventLoop::AllEvents, 5);
        return std::pair(ms(Clock::now() - start), work() - busy);
    };

    next([&] { frame->show(); });
    QJsonObject result;
    result["start"] = std::round(sinceProcessStart());
    result["lines"] = editor->note()->lineCount();
    editor->forceActiveFocus();
    wait(1500);
    result["memory"] = round1(memory());

    QList<double> late, busy;
    const auto size = frame->size();
    for (int i = 0; i < 40; ++i)
    {
        const auto [time, cost] =
            next([&] { frame->resize(size.width() - 200 + (i * 37) % 200, size.height()); });
        late += time;
        busy += cost;
        wait(30);
    }
    result["resize"] = spread(busy);
    result["resizeShown"] = spread(late);
    frame->resize(size);
    wait(100);

    late.clear(), busy.clear();
    double blocked = 0;
    auto beat = Clock::now();
    QTimer pulse;
    pulse.setTimerType(Qt::PreciseTimer);
    QObject::connect(&pulse, &QTimer::timeout, frame, [&] {
        blocked = std::max(blocked, ms(Clock::now() - beat));
        beat = Clock::now();
    });
    pulse.start(1);
    editor->setCursor(editor->note()->lineCount() / 2, 0);
    wait(200);
    beat = Clock::now(), blocked = 0;
    for (int i = 0; i < 60; ++i)
    {
        const auto [time, cost] = next([&] {
            QInputMethodEvent event;
            event.setCommitString(i % 6 == 5 ? QStringLiteral(" ") : QStringLiteral("ə"));
            QCoreApplication::sendEvent(editor, &event);
        });
        late += time;
        busy += cost;
        wait(40);
    }
    wait(1500);
    pulse.stop();
    result["letter"] = spread(busy);
    result["letterShown"] = spread(late);
    result["longestBlock"] = round1(blocked);

    const bool wheel = qEnvironmentVariableIsSet("ZEHIN_BENCH_WHEEL");
    if (wheel) {
        auto *settings = engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        settings->setProperty("scrollSpeed", 3.);
        settings->setProperty("bodySize", 21);
    }
    editor->setContentY(0);
    wait(200);
    const double hz = frame->screen()->refreshRate();
    int steps = 0;
    bool moving = true;
    QObject::connect(frame, &QQuickWindow::afterAnimating, frame, [&] {
        if (moving)
        {
            if (!wheel)
                editor->setContentY(editor->contentY() + 24);
            else if (steps++ % 16 == 0)
            {
                QWheelEvent event({100, 100}, {}, {0, -15}, {0, -120}, Qt::NoButton,
                                  Qt::NoModifier, Qt::NoScrollPhase, false);
                QCoreApplication::sendEvent(editor, &event);
            }
            frame->update();
        }
    });
    {
        std::lock_guard guard(lock);
        shown.clear();
    }
    const auto before = work();
    frame->update();
    wait(3000);
    moving = false;
    const auto spent = work() - before;
    lock.lock();
    const auto frames = shown;
    lock.unlock();
    // The first frames come before the rhythm is there.
    QList<double> gaps;
    for (int i = 6; i < frames.size(); ++i)
        gaps += ms(frames[i] - frames[i - 1]);
    // Screens rarely keep exactly to the rate they report, so their own rhythm counts,
    // unless it is so slow that every other frame is missing.
    auto sorted = gaps;
    std::sort(sorted.begin(), sorted.end());
    double rhythm = sorted.value(sorted.size() / 2);
    if (rhythm <= 0 || rhythm > 1250 / hz)
        rhythm = 1000 / hz;
    int dropped = 0;
    for (const auto gap : gaps)
        dropped += std::max(0, int(std::lround(gap / rhythm)) - 1);
    result["screen"] = std::round(hz);
    result["scroll"] = QJsonObject{{"frames", frames.size()},
                                   {"dropped", dropped},
                                   {"work", round1(spent / std::max<qsizetype>(1, frames.size()))},
                                   {"gap", spread(gaps)}};
    if (wheel)
        result["wheelDistance"] = editor->contentY();
    result["memoryAfter"] = round1(memory());
    fputs(QJsonDocument(result).toJson(), stdout);
    workspace->finish();
    return 0;
}
