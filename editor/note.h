// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "zehin.h"
#include <QObject>
#include <QTimer>
#include <QtQml/qqmlregistration.h>
#include <memory>
#include <tuple>

Q_DECLARE_METATYPE(ZChange)

inline bool operator==(ZPos a, ZPos b)
{
    return a.line == b.line && a.col == b.col;
}
inline auto operator<=>(ZPos a, ZPos b)
{
    return std::tie(a.line, a.col) <=> std::tie(b.line, b.col);
}

class Note : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Open a note from a folder")
    Q_PROPERTY(QString path READ path NOTIFY pathChanged)
    Q_PROPERTY(bool dirty READ dirty NOTIFY dirtyChanged)
    Q_PROPERTY(bool readOnly READ readOnly CONSTANT)
    Q_PROPERTY(int words READ words NOTIFY wordsChanged)
    Q_PROPERTY(int displayWords READ displayWords NOTIFY displayWordsChanged)
    Q_PROPERTY(bool recoveryDamaged READ recoveryDamaged NOTIFY recoveryChanged)
    Q_PROPERTY(QString journalError READ journalError NOTIFY recoveryChanged)
public:
    static std::unique_ptr<Note> open(
        const QString &path, QString *error = nullptr, const QString &state = { });
    struct Draft {
        QString path;
        QString text;
        // The file of that name is another one now.
        bool detached = false;

    private:
        friend class Note;
        std::shared_ptr<ZDraft> source;
    };
    static QList<Draft> recoveries(const QString &state = { }, QString *error = nullptr);
    // The destination must be a new file. A failed write leaves the draft available.
    static bool recover(const Draft &draft, const QString &path, QString *error = nullptr);
    // Saved versions are found by the path of their note. Call this after
    // moving a note or a folder.
    static void moveHistory(const QString &from, const QString &to, const QString &state = { });
    ~Note() override;
    QString path() const { return m_path; }
    bool dirty() const { return z_note_dirty(handle); }
    bool readOnly() const { return z_note_read_only(handle); }
    int words() const { return int(z_note_words(handle)); }
    // -1 while counting. Only views still reading this property request more work.
    int displayWords();
    bool recoveryDamaged() const { return z_note_recovery_damaged(handle); }
    // A draft of this name belongs to an earlier file. It is in recoveries().
    bool draftLeft() const { return z_note_draft_left(handle); }
    // The file was not there at the last look. The text waits in the journal
    // and is among the recoveries once the note is closed.
    bool absent() const { return gone; }
    QString journalError() const;
    void prepareForEditing() { z_note_prepare_for_editing(handle); }
    std::shared_ptr<ZMemoryText> memoryText();
    void setAutosavePaused(bool paused);
    bool autosavePaused() const { return pausedAutosave; }
    int lineCount() const { return int(z_note_line_count(handle)); }
    QString line(int i) const;
    QString slice(ZPos from, ZPos to) const;
    ZBlock block(int i) const { return z_note_block(handle, i); }
    QList<ZSpan> spans(int i) const;
    struct Link {
        QString target;
        bool wiki = false; // it names a note, as in [[note]]
    };
    // The link at this letter. Its target is empty if there is none.
    Link link(ZPos p) const;
    struct Property {
        QString name;
        QStringList values;
        int line = 0; // of the last value
        bool list = false;
    };
    // The front matter, or nothing if it cannot be shown this way.
    QList<Property> properties() const;
    bool canUndo() const { return z_note_can_undo(handle); }
    bool canRedo() const { return z_note_can_redo(handle); }
    void breakUndo() { z_note_break_undo(handle); }
    void replace(ZPos from, ZPos to, const QString &text);
    void toggleTask(int line);
    void undo();
    void redo();
    void moved(const QString &path);
    // Looks for outside changes in the background.
    void checkDisk();
    bool applyingDiskChanges() const { return applyingDisk; }
    ZPos mapPosition(ZPos p) const { return z_note_map_position(handle, p); }
    Q_INVOKABLE QStringList savedVersions() const;
    // Puts text back that another program removed after this version. What
    // is in the note now stays.
    bool bringBack(const QString &version);
    // The person has seen the offer to do so. Otherwise it comes again the
    // next time the note is opened.
    void answered(const QString &version);
    // For an empty note. Keeps the line endings of the other one.
    void copyFrom(const Note &other);
    // Waits until unsaved text is in the file or saving has failed. For
    // closing, switching and quitting: ask dirty() afterwards.
    Q_INVOKABLE void flush();
    // Saves in the background. saved() or saveFailed() tells how it went.
    Q_INVOKABLE void save();
    // Like save(), but only if there is something to save, and never brings
    // back a file that was deleted outside.
    Q_INVOKABLE void autosave();
    bool saving() const { return z_note_busy(handle); }

signals:
    void changed(ZChange change);
    void pathChanged();
    void dirtyChanged();
    void wordsChanged();
    void displayWordsChanged();
    // The text as it was when the save began is in the file. dirty() stays
    // true if more has been typed since.
    void saved();
    void saveFailed(QString reason);
    void conflict(QString copyPath);
    void textRemoved(QString version);
    void missing();
    void recovered();
    void recoveryChanged();
    void merged();
    void settled();

private:
    Note(QString path, ZNote *note);
    void edited(ZChange change);
    void collect(bool wait = false);
    void start(bool write);
    void schedule();
    void notifyDirty();
    void checkJournal();

    QString m_path;
    ZNote *handle;
    QTimer idle, deadline;
    bool wasDirty = false;
    bool countingWords = false;
    bool applyingDisk = false;
    bool gone = false;
    bool missingFile = false; // and its folder is there
    bool pausedAutosave = false;
    QString lastJournalError;
    bool wasDamaged = false;
};
