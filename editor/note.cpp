// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "note.h"
#include "text.h"
#include <QDir>
#include <QFileInfo>
#include <QFutureWatcher>
#include <QScopedValueRollback>
#include <QStandardPaths>
#include <QtConcurrentRun>

namespace
{
QString statePath(const QString &state)
{
    return state.isEmpty() ? QStandardPaths::writableLocation(QStandardPaths::StateLocation) : state;
}

// The core gives Windows paths with backslashes, Qt compares them with slashes.
QString pathText(ZText path)
{
    return QDir::fromNativeSeparators(copyText(path));
}
}

std::unique_ptr<Note> Note::open(const QString &path, QString *error, const QString &state)
{
    const auto file = QFileInfo(path).absoluteFilePath();
    const auto root = statePath(state);
    auto *n = z_note_open(view(file.toUtf8()), view(root.toUtf8()));
    if (error)
        *error = n ? QString() : copyText(z_error());
    return n ? std::unique_ptr<Note>(new Note(file, n)) : nullptr;
}

QList<Note::Draft> Note::recoveries(const QString &state, QString *error)
{
    QList<Draft> drafts;
    const auto append = [](void *context, ZDraft *source, ZText path, ZText text) {
        Draft draft;
        draft.source.reset(source, z_draft_close);
        draft.path = pathText(path);
        draft.text = copyText(text);
        draft.detached = z_draft_detached(source);
        if (draft.text.startsWith(QChar(QChar::ByteOrderMark)))
            draft.text.remove(0, 1);
        static_cast<QList<Draft> *>(context)->append(std::move(draft));
    };
    const bool ok = z_note_recoveries(view(statePath(state).toUtf8()), append, &drafts);
    if (error)
        *error = ok ? QString() : copyText(z_error());
    return drafts;
}

bool Note::recover(const Draft &draft, const QString &path, QString *error)
{
    if (!draft.source) {
        if (error)
            *error = tr("This draft is no longer available.");
        return false;
    }
    const auto file = QFileInfo(path).absoluteFilePath().toUtf8();
    const bool ok = z_draft_recover(draft.source.get(), view(file));
    if (error)
        *error = ok ? QString() : copyText(z_error());
    return ok;
}

void Note::moveHistory(const QString &from, const QString &to, const QString &state)
{
    const auto root = statePath(state).toUtf8();
    z_history_move(view(root), view(QFileInfo(from).absoluteFilePath().toUtf8()),
        view(QFileInfo(to).absoluteFilePath().toUtf8()));
}

QStringList Note::savedVersions() const
{
    QStringList versions;
    z_note_saved_versions(
        handle,
        [](void *context, ZText path) { static_cast<QStringList *>(context)->append(pathText(path)); },
        &versions);
    return versions;
}

bool Note::bringBack(const QString &version)
{
    ZChange change;
    if (readOnly() || !z_note_bring_back(handle, view(version.toUtf8()), &change))
        return false;
    edited(change);
    save();
    return true;
}

void Note::answered(const QString &version)
{
    z_note_answered(handle, view(version.toUtf8()));
    const auto next = pathText(z_note_take_removed_version(handle));
    if (!next.isEmpty())
        emit textRemoved(next);
}

void Note::copyFrom(const Note &other)
{
    edited(z_note_copy(other.handle, handle));
}

std::shared_ptr<ZMemoryText> Note::memoryText()
{
    prepareForEditing();
    return { z_note_memory_text(handle), z_memory_text_close };
}

void Note::setAutosavePaused(bool paused)
{
    if (pausedAutosave == paused)
        return;
    pausedAutosave = paused;
    if (paused) {
        idle.stop();
        deadline.stop();
    } else if (dirty() && !missingFile && !saving()) {
        schedule();
    }
}

Note::Note(QString path, ZNote *note)
    : m_path(std::move(path))
    , handle(note)
    , wasDirty(dirty())
{
    for (auto timer : { &idle, &deadline }) {
        timer->setSingleShot(true);
        timer->setTimerType(Qt::PreciseTimer);
        connect(timer, &QTimer::timeout, this, &Note::autosave);
    }
    // Comes from the threads of the core. Closing the handle joins them, so
    // the note is still there.
    const auto ready = [](void *context) {
        auto *note = static_cast<Note *>(context);
        QMetaObject::invokeMethod(note, [note] { note->collect(); }, Qt::QueuedConnection);
    };
    z_note_on_ready(handle, ready, this);
    checkJournal();
    const auto removed = pathText(z_note_take_removed_version(handle));
    if (!removed.isEmpty())
        QTimer::singleShot(0, this, [this, removed] { emit textRemoved(removed); });
    if (z_note_recovered(handle)) {
        QTimer::singleShot(0, this, &Note::recovered);
        gone = !QFileInfo::exists(m_path);
        missingFile = gone && QFileInfo(m_path).dir().exists();
        if (missingFile)
            QTimer::singleShot(0, this, [this] {
                if (missingFile)
                    emit missing();
            });
        else
            schedule();
    }
}

Note::~Note()
{
    flush();
    z_note_close(handle);
}

int Note::displayWords()
{
    if (countingWords)
        return -1;
    auto *next = z_note_word_batch(handle);
    if (!next)
        return words();
    countingWords = true;
    // The worker owns a small snapshot. Closing a note never waits for it.
    const std::shared_ptr<ZWordBatch> batch(next, z_word_batch_close);
    auto *watcher = new QFutureWatcher<void>(this);
    connect(watcher, &QFutureWatcher<void>::finished, this, [this, watcher, batch] {
        watcher->deleteLater();
        z_note_accept_words(handle, batch.get());
        countingWords = false;
        emit displayWordsChanged();
    });
    watcher->setFuture(QtConcurrent::run([batch] { z_word_batch_count(batch.get()); }));
    return -1;
}

QString Note::line(int i) const
{
    return copyText(z_note_line(handle, i));
}
QString Note::slice(ZPos from, ZPos to) const
{
    return copyText(z_note_slice(handle, from, to));
}
QList<ZSpan> Note::spans(int i) const
{
    const auto s = z_note_spans(handle, i);
    return s.len ? QList<ZSpan>(s.ptr, s.ptr + s.len) : QList<ZSpan>();
}
QList<Note::Property> Note::properties() const
{
    QList<Property> result;
    const size_t count = z_note_property_count(handle);
    for (size_t i = 0; i < count; ++i) {
        const auto p = z_note_property(handle, i);
        const auto values = copyText(p.values);
        result.append({ copyText(p.name), values.isEmpty() ? QStringList() : values.split('\n'),
            int(p.line), p.list });
    }
    return result;
}

void Note::replace(ZPos from, ZPos to, const QString &text)
{
    if (!readOnly() && (from != to || !text.isEmpty()))
        edited(z_note_replace(handle, from, to, view(text.toUtf8())));
}

void Note::undo()
{
    edited(z_note_undo(handle));
}
void Note::redo()
{
    edited(z_note_redo(handle));
}
void Note::toggleTask(int line)
{
    edited(z_note_toggle_task(handle, line));
}

void Note::notifyDirty()
{
    if (wasDirty != dirty()) {
        wasDirty = dirty();
        emit dirtyChanged();
    }
}

Note::Link Note::link(ZPos p) const
{
    const auto link = z_note_link(handle, p);
    return { copyText(link.target), link.wiki };
}
QString Note::journalError() const
{
    return copyText(z_note_journal_error(handle));
}

void Note::checkJournal()
{
    const auto error = journalError();
    if (lastJournalError != error || wasDamaged != recoveryDamaged()) {
        lastJournalError = error;
        wasDamaged = recoveryDamaged();
        emit recoveryChanged();
    }
}

void Note::schedule()
{
    if (missingFile || pausedAutosave)
        return;
    idle.start(500);
    if (!deadline.isActive())
        deadline.start(3000);
}

void Note::edited(ZChange c)
{
    if (!c.removed && !c.added)
        return;
    schedule();
    emit changed(c);
    emit wordsChanged();
    emit displayWordsChanged();
    notifyDirty();
    checkJournal();
}

void Note::moved(const QString &path)
{
    // What the running operation has to say is about the old name.
    while (saving())
        collect(true);
    m_path = QFileInfo(path).absoluteFilePath();
    z_note_moved(handle, view(m_path.toUtf8()));
    gone = missingFile = false;
    emit pathChanged();
    checkJournal();
    if (dirty())
        schedule();
}

void Note::flush()
{
    // A running save may already have the last letter, and a running check
    // may find out that the file is gone.
    while (saving())
        collect(true);
    if (!dirty() || missingFile)
        return;
    bool failed = false;
    const auto watch = connect(this, &Note::saveFailed, this, [&failed] { failed = true; });
    start(true);
    while (saving())
        collect(true);
    disconnect(watch);
    if (dirty() && !missingFile && !failed)
        emit saveFailed(tr("Another program is still writing to this file."));
}

void Note::autosave()
{
    if (dirty() && !missingFile && !pausedAutosave)
        start(true);
}

void Note::save()
{
    start(true);
}
void Note::checkDisk()
{
    start(false);
}

void Note::start(bool write)
{
    if (readOnly())
        return;
    if (write) {
        // Only an explicit save reaches here after a deletion. If that
        // attempt fails, retry it just like any other requested write.
        missingFile = false;
        idle.stop();
        deadline.stop();
    }
    z_note_start(handle, write);
}

// Applies what a save or check has found, one operation at a time.
void Note::collect(bool wait)
{
    const bool localEdits = dirty();
    const auto event = z_note_collect(handle, wait);
    if (event.kind == ZPending) {
        checkJournal();
        return;
    }
    QStringList conflicts;
    if (event.kind == ZConflict)
        conflicts.append(pathText(event.copy));
    const auto reason = event.kind == ZError ? copyText(z_error()) : QString();
    for (auto path = z_note_take_conflict(handle); path.len; path = z_note_take_conflict(handle))
        conflicts.append(pathText(path));
    const auto removed = pathText(z_note_take_removed_version(handle));

    // Reconciling the document can succeed even if the subsequent write
    // fails. Notify every view once, with positions mapped through all hunks.
    if (auto count = z_note_disk_change_count(handle)) {
        auto last = z_note_disk_change(handle, 0);
        auto change = z_note_disk_change(handle, count - 1);
        change.removed = last.first + last.removed - change.first;
        // Asking for lineCount before a disk check would parse every unseen
        // tab, even when nothing changed. The hunks give the same delta.
        qsizetype lines = qsizetype(change.removed);
        for (size_t i = 0; i < count; ++i) {
            const auto hunk = z_note_disk_change(handle, i);
            lines += qsizetype(hunk.added) - qsizetype(hunk.removed);
        }
        change.added = size_t(lines);
        {
            QScopedValueRollback guard(applyingDisk, true);
            emit changed(change);
        }
        emit wordsChanged();
        emit displayWordsChanged();
        // A plain reload also moves cursors. Only a merge leaves local
        // edits to save on top of the new disk version.
        if (localEdits && dirty())
            emit merged();
    }
    notifyDirty();
    checkJournal();
    for (const auto &path : std::as_const(conflicts))
        emit conflict(path);
    if (!removed.isEmpty())
        emit textRemoved(removed);

    if (event.kind == ZError) {
        if (dirty() && !missingFile && !pausedAutosave)
            idle.start(1000);
        emit saveFailed(reason);
        emit settled();
        return;
    }
    if (event.kind == ZMissing) {
        // A missing volume may return. A deleted file needs an explicit save.
        gone = true;
        missingFile = QFileInfo(m_path).dir().exists();
        if (missingFile) {
            idle.stop();
            deadline.stop();
            emit missing();
        } else {
            if (dirty() && !pausedAutosave)
                idle.start(1000);
            emit saveFailed(tr("The folder is not reachable."));
        }
        emit settled();
        return;
    }
    gone = missingFile = false;
    if (dirty() && !saving() && !idle.isActive() && !pausedAutosave)
        schedule();
    if (event.saved)
        emit saved();
    emit settled();
}
