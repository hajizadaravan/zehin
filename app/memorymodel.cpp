// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "memorymodel.h"
#include "tabs.h"
#include "text.h"
#include "treemodel.h"
#include <QDir>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QThread>
#include <QThreadPool>
#include <QtConcurrentRun>

namespace
{
QThreadPool *memoryPool()
{
    static QThreadPool pool;
    static const auto setup = [] {
        pool.setMaxThreadCount(1);
        pool.setThreadPriority(QThread::LowPriority);
        return true;
    }();
    Q_UNUSED(setup)
    return &pool;
}

Editor::LineAuthor parseAuthor(const QJsonObject &o)
{
    Editor::LineAuthor a;
    const auto kind = o[QStringLiteral("kind")].toString();
    if (kind == QStringLiteral("you"))
        a.kind = Editor::LineAuthor::You;
    else if (kind == QStringLiteral("through"))
        a.kind = Editor::LineAuthor::Through;
    else if (kind == QStringLiteral("agent"))
        a.kind = Editor::LineAuthor::Agent;
    else if (kind == QStringLiteral("outside"))
        a.kind = Editor::LineAuthor::Outside;
    else if (kind == QStringLiteral("unknown"))
        a.kind = Editor::LineAuthor::Unknown;
    a.agent = o[QStringLiteral("agent")].toString();
    a.model = o[QStringLiteral("model")].toString();
    a.session = o[QStringLiteral("session")].toString();
    if (!o[QStringLiteral("time")].isNull())
        a.time = o[QStringLiteral("time")].toInteger();
    a.remote = o[QStringLiteral("remote")].toBool();
    a.unsaved = o[QStringLiteral("unsaved")].toBool();
    a.fromBefore = o[QStringLiteral("fromBefore")].toBool();
    return a;
}

QJsonObject parseAnswer(const ZAnswer &answer, bool *ok, QString *code, QString *message)
{
    const auto raw = copyText(answer.text);
    const auto obj = QJsonDocument::fromJson(raw.toUtf8()).object();
    *ok = answer.ok;
    if (!answer.ok) {
        *code = obj[QStringLiteral("code")].toString();
        *message = obj[QStringLiteral("message")].toString();
    }
    return obj;
}
} // namespace

MemoryController::MemoryController(QObject *parent) : QObject(parent)
{
    authorTimer.setSingleShot(true);
    connect(&authorTimer, &QTimer::timeout, this, &MemoryController::dispatchAuthors);
    connect(&authorJob, &QFutureWatcher<AuthorReply>::finished, this, [this] {
        handleAuthors(authorJob.result());
    });
    connect(&reviewJob, &QFutureWatcher<ReviewReply>::finished, this, [this] {
        handleReview(reviewJob.result());
    });
}

MemoryController::~MemoryController()
{
    authorTimer.stop();
    if (authorJob.isRunning())
        authorJob.waitForFinished();
    if (reviewJob.isRunning())
        reviewJob.waitForFinished();
}

QString MemoryController::stateDir() const
{
    const auto env = qEnvironmentVariable("ZEHIN_STATE");
    return QDir::cleanPath(env.isEmpty() ? storage : env);
}

Note *MemoryController::currentNote() const
{
    return tabs ? tabs->note() : nullptr;
}

QString MemoryController::currentPath() const
{
    return tabs ? tabs->path() : QString();
}

Editor *MemoryController::currentEditor() const
{
    return tabs ? tabs->attachedEditor() : nullptr;
}

void MemoryController::setActive(bool on)
{
    if (enabled == on)
        return;
    enabled = on;
    if (!enabled) {
        if (auto *ed = currentEditor())
            ed->clearAuthors();
    }
    emit activeChanged();
}

void MemoryController::open(const QString &folder, const QString &stateStorage, Tabs *pages, TreeModel *files)
{
    ++folderGeneration;
    ++authorTicket;
    authorTimer.stop();
    authorQueued = false;
    root = folder;
    storage = stateStorage;
    if (tabs != pages) {
        if (tabs)
            disconnect(tabs, nullptr, this, nullptr);
        tabs = pages;
        if (tabs) {
            connect(tabs, &Tabs::currentChanged, this, &MemoryController::onCurrentChanged);
            connect(tabs, &Tabs::editorChanged, this, &MemoryController::onCurrentChanged);
        }
    }
    tree = files;
    tracks.clear();
    problem.clear();
    emit errorChanged();
    const bool asked = !root.isEmpty() && z_agents_ask(view(root.toUtf8()));
    setActive(asked);
    if (asked) {
        loadReview();
        onCurrentChanged();
    }
}

void MemoryController::close()
{
    ++folderGeneration;
    ++authorTicket;
    authorTimer.stop();
    authorQueued = false;
    root.clear();
    tracks.clear();
    problem.clear();
    emit errorChanged();
    setActive(false);
}

void MemoryController::refresh()
{
    if (root.isEmpty())
        return;
    const bool asked = z_agents_ask(view(root.toUtf8()));
    if (!asked) {
        setActive(false);
        return;
    }
    if (!enabled)
        setActive(true);
    loadReview();
    scheduleAuthors(true);
}

void MemoryController::observe(Note *note)
{
    if (!note || tracks.contains(note))
        return;
    tracks.insert(note, NoteTrack{});
    connect(note, &QObject::destroyed, this, [this, note] { tracks.remove(note); });
    connect(note, &Note::changed, this, [this, note] {
        auto &track = tracks[note];
        ++track.editRev;
        if (note->applyingDiskChanges()) {
            if (enabled && !note->dirty() && !note->readOnly())
                track.base = note->memoryText();
            else
                track.base.reset();
            if (note == currentNote() && enabled)
                scheduleAuthors(true);
        } else if (note == currentNote() && enabled) {
            scheduleAuthors(false);
        }
    });
    connect(note, &Note::saved, this, [this, note] {
        auto &track = tracks[note];
        if (enabled && !note->dirty() && !note->readOnly())
            track.base = note->memoryText();
        if (note == currentNote() && enabled)
            scheduleAuthors(true);
    });
}

void MemoryController::onCurrentChanged()
{
    ++authorTicket;
    authorTimer.stop();
    auto *ed = currentEditor();
    auto *note = currentNote();
    if (!enabled || !note || !ed || root.isEmpty()) {
        if (ed)
            ed->clearAuthors();
        return;
    }
    observe(note);
    auto &track = tracks[note];
    if (!track.base && !note->dirty() && !note->readOnly())
        track.base = note->memoryText();
    scheduleAuthors(true);
}

void MemoryController::scheduleAuthors(bool immediate)
{
    if (!enabled || root.isEmpty() || !currentNote() || !currentEditor())
        return;
    if (authorRunning) {
        authorQueued = true;
        return;
    }
    authorTimer.start(immediate ? 0 : 35);
}

void MemoryController::dispatchAuthors()
{
    if (!enabled || root.isEmpty())
        return;
    auto *note = currentNote();
    auto *ed = currentEditor();
    const auto path = currentPath();
    if (!note || !ed || path.isEmpty())
        return;
    if (authorRunning) {
        authorQueued = true;
        return;
    }
    observe(note);
    auto &track = tracks[note];
    if (!track.base && !note->dirty() && !note->readOnly())
        track.base = note->memoryText();
    const auto base = track.base;
    const auto current = note->memoryText();
    const quint64 rev = track.editRev;
    const quint64 ticket = ++authorTicket;
    const QString folder = root;
    const QString state = stateDir();
    const int delay = testDelayMs;
    authorRunning = true;
    authorQueued = false;
    authorJob.setFuture(QtConcurrent::run(
        memoryPool(), [folder, state, path, base, current, rev, ticket, delay]() -> AuthorReply {
            if (delay > 0)
                QThread::msleep(static_cast<unsigned long>(delay));
            AuthorReply reply;
            reply.ticket = ticket;
            reply.editRev = rev;
            reply.path = path;
            const auto rUtf8 = folder.toUtf8();
            const auto sUtf8 = state.toUtf8();
            const auto nUtf8 = path.toUtf8();
            const auto ans = z_memory_authors(view(rUtf8), view(sUtf8), view(nUtf8), base.get(), current.get());
            const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
            if (!reply.ok) {
                reply.disabled = reply.code == QStringLiteral("disabled");
                return reply;
            }
            const int lines = obj[QStringLiteral("lines")].toInt();
            reply.authors.resize(qMax(0, lines));
            for (const auto &v : obj[QStringLiteral("runs")].toArray()) {
                const auto run = v.toObject();
                const int first = run[QStringLiteral("first")].toInt();
                const int count = run[QStringLiteral("count")].toInt();
                const auto who = parseAuthor(run[QStringLiteral("author")].toObject());
                for (int i = first; i < first + count && i < reply.authors.size(); ++i)
                    if (i >= 0)
                        reply.authors[i] = who;
            }
            return reply;
        }));
}

void MemoryController::handleAuthors(const AuthorReply &reply)
{
    authorRunning = false;
    if (reply.disabled) {
        setActive(false);
        return;
    }
    auto *note = currentNote();
    auto *ed = currentEditor();
    const bool fresh = enabled && note && ed && reply.ticket == authorTicket
        && reply.path == currentPath() && tracks.value(note).editRev == reply.editRev;
    if (fresh && reply.ok) {
        ed->setAuthors(reply.authors);
        emit authorsUpdated(reply.path);
    }
    if (authorQueued && enabled) {
        authorQueued = false;
        dispatchAuthors();
    }
}

void MemoryController::loadReview()
{
    if (!enabled || root.isEmpty())
        return;
    dispatchReview(-1);
}

void MemoryController::setReviewEnabled(bool on)
{
    if (!enabled || root.isEmpty() || review == on)
        return;
    review = on;
    emit reviewEnabledChanged();
    dispatchReview(on ? 1 : 0);
}

void MemoryController::dispatchReview(int mode)
{
    if (reviewJob.isRunning()) {
        // A write supersedes a pending read.
        if (mode >= 0 || pendingReviewMode < 0)
            pendingReviewMode = mode;
        return;
    }
    const QString folder = root;
    const QString state = stateDir();
    const quint64 gen = folderGeneration;
    reviewJob.setFuture(QtConcurrent::run(memoryPool(), [folder, state, gen, mode]() -> ReviewReply {
        ReviewReply reply;
        reply.generation = gen;
        reply.write = mode >= 0;
        const auto rUtf8 = folder.toUtf8();
        const auto sUtf8 = state.toUtf8();
        const auto ans = z_memory_review(view(rUtf8), view(sUtf8), mode);
        const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
        if (reply.ok)
            reply.enabled = obj[QStringLiteral("enabled")].toBool(mode != 0);
        else
            reply.disabled = reply.code == QStringLiteral("disabled");
        return reply;
    }));
}

void MemoryController::handleReview(const ReviewReply &reply)
{
    const int queued = std::exchange(pendingReviewMode, -2);
    if (reply.generation == folderGeneration) {
        if (reply.disabled) {
            setActive(false);
            return;
        }
        if (!reply.ok) {
            if (reply.write) {
                review = !review;
                emit reviewEnabledChanged();
                fail(reply.code, reply.message);
            }
        } else if (queued < 0 && review != reply.enabled) {
            review = reply.enabled;
            emit reviewEnabledChanged();
        }
    }
    if (queued >= -1 && enabled && !root.isEmpty())
        dispatchReview(queued);
}

void MemoryController::fail(const QString &code, const QString &message)
{
    problem = explainError(code, message);
    emit errorChanged();
    emit toast(problem, {});
}

QString MemoryController::explainError(const QString &code, const QString &message) const
{
    if (code == QStringLiteral("stale"))
        return tr("This changed before your action ran. The list has been refreshed; check it and try again.");
    if (code == QStringLiteral("changed"))
        return tr("The note changed on disk before this could finish. Check the note and try again.");
    if (code == QStringLiteral("busy"))
        return tr("An agent or another command is still writing to this note. Wait a moment and try again.");
    if (code == QStringLiteral("overlap"))
        return tr("A later edit touched the same lines, so this change cannot be put back automatically. Edit the note by hand if you still want it back.");
    if (code == QStringLiteral("ambiguous"))
        return tr("This text appears in more than one place, or it is not clear which side to change. Open the note and update it by hand.");
    if (code == QStringLiteral("rule"))
        return tr("Rules notes cannot be changed from here. Open the note or run zehin approve in a terminal.");
    if (code == QStringLiteral("history_gap"))
        return tr("Part of this note’s history is missing, so this change cannot be put back automatically. Edit the note by hand.");
    if (code == QStringLiteral("missing"))
        return tr("This note or change is no longer there. Refresh to see the current list.");
    if (code == QStringLiteral("disabled"))
        return tr("Memory is not turned on for this folder. Set up a second brain in Settings, under Files.");
    if (code == QStringLiteral("damaged"))
        return tr("The memory history could not be read. Reopen the folder or run zehin status to check it.");
    if (code == QStringLiteral("invalid"))
        return tr("This request could not be completed. Refresh and try again.");
    if (code == QStringLiteral("io"))
        return tr("Could not read or write the note on disk. Check free space and permissions, then try again.");
    if (code == QStringLiteral("displaced"))
        return tr("Your change was saved, and another edit was kept in a copy beside the note. Check both before taking further action.");
    return message.trimmed().isEmpty() ? tr("Could not complete this memory action. Try again.") : message;
}
