// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "reason.h"
#include "workspace.h"
#include <QDesktopServices>
#include <QDirIterator>
#include <QRegularExpression>

// Where the links in a note lead.

namespace
{
// A heading and the link to it can differ in spaces, hyphens and signs.
QString letters(const QString &s)
{
    QString result;
    for (const auto c : s)
        if (c.isLetterOrNumber() || c.isMark() || c.isSurrogate())
            result += c.toLower();
    return result;
}

// The line of a heading, or of a paragraph that carries a name (^name) at its end.
int lineOf(const Note &note, const QString &place)
{
    const auto name = place.section('#', -1);
    const auto wanted = letters(name);
    for (int i = 0; i < note.lineCount(); ++i)
        if (name.startsWith('^') ? note.line(i).trimmed().endsWith(' ' + name)
                                 : note.block(i).kind == ZHeading && letters(note.line(i)) == wanted)
            return i;
    return -1;
}

// Files that only show something. A note must not be able to start a program.
bool harmless(const QString &path)
{
    static const QSet<QString> kinds = {"pdf", "png",  "jpg", "jpeg", "gif", "webp", "avif", "bmp", "mp3",
                                        "ogg", "opus", "wav", "flac", "m4a", "mp4",  "webm", "mkv", "mov"};
    return kinds.contains(QFileInfo(path).suffix().toLower());
}
} // namespace

// A file that belongs to the notes but is not one, such as a picture.
QString Workspace::attachment(const QString &name, bool anywhere) const
{
    const QDir folder(root);
    for (const auto &from : {parentOf(pages.path()), QString()})
    {
        const QFileInfo file(folder.filePath(QDir::cleanPath(from + '/' + name).remove(QRegularExpression("^/+"))));
        if (file.isFile() && file.canonicalFilePath().startsWith(root + '/'))
            return file.canonicalFilePath();
    }
    if (anywhere && !QFileInfo(name).suffix().isEmpty())
        for (QDirIterator it(root, {QFileInfo(name).fileName()}, QDir::Files, QDirIterator::Subdirectories);
             it.hasNext();)
            if (const auto path = it.next(); path.endsWith('/' + name))
                return path;
    return {};
}

void Workspace::follow(QString target, bool wiki)
{
    target = target.trimmed();
    if (!vault || target.isEmpty())
        return;
    static const QRegularExpression scheme("^([a-z][a-z0-9+.-]+):", QRegularExpression::CaseInsensitiveOption);
    const auto kind = scheme.match(target).captured(1).toLower();
    if (QStringList{"http", "https", "mailto"}.contains(kind))
    {
        if (!QDesktopServices::openUrl(QUrl(target)))
            fail(tr("Could not open this link."));
        return;
    }
    if (!wiki && !kind.isEmpty())
    {
        fail(tr("Links of this kind are not opened from a note."));
        return;
    }
    // The name of a note may have the sign of a heading in it.
    const bool sharp = wiki && target.contains('#') && !files.find(target, parentOf(pages.path()), true).isEmpty();
    auto name = sharp ? target : target.section('#', 0, 0), place = sharp ? QString() : target.section('#', 1);
    if (!wiki)
    {
        name = QUrl::fromPercentEncoding(name.toUtf8());
        place = QUrl::fromPercentEncoding(place.toUtf8());
    }
    name = name.trimmed().replace('\\', '/');
    if (!name.isEmpty())
    {
        const auto path = files.find(name, parentOf(pages.path()), wiki);
        if (path.isEmpty())
        {
            if (const auto file = attachment(name, wiki); !file.isEmpty())
            {
                if (!harmless(file))
                    fail(tr("Files of this kind are not opened from a note."));
                else if (!QDesktopServices::openUrl(QUrl::fromLocalFile(file)))
                    fail(tr("Could not open this link."));
                return;
            }
            // Where the note would be if it were written now.
            const auto beside = wiki && (name.contains('/') || !preferences.newNoteBeside())
                                    ? QString()
                                    : parentOf(pages.path());
            wanted = QDir::cleanPath(name.startsWith('/') || beside.isEmpty() ? name : beside + '/' + name);
            while (wanted.startsWith('/'))
                wanted.remove(0, 1);
            if (wanted.endsWith(".md", Qt::CaseInsensitive))
                wanted.chop(3);
            if (wanted.isEmpty() || wanted.startsWith(".."))
            {
                fail(tr("This link leads out of the folder."));
                return;
            }
            offer = Offer::Create;
            emit toast(tr("There is no note called “%1”.").arg(wanted.section('/', -1)), tr("Create"));
            return;
        }
        if (!pages.open(path))
            return;
    }
    if (place.isEmpty() || !pages.note())
        return;
    if (const int line = lineOf(*pages.note(), place); line >= 0)
        pages.goTo(line);
    else
        emit toast(tr("There is no heading called “%1” in this note.").arg(place.section('#', -1)), {});
}

bool Workspace::openAt(QString path, int line, int from, int to, bool inNewTab)
{
    if (!pages.open(path, inNewTab))
        return false;
    pages.goTo(line, from, to);
    return true;
}

// Makes the note that a link asked for, and the folders on the way to it.
void Workspace::createWanted()
{
    if (!vault || wanted.isEmpty())
        return;
    const auto steps = std::exchange(wanted, {}).split('/');
    for (const auto &step : steps)
        if (z_vault_check_name(vault.get(), {}, view(step.toUtf8())) == ZReserved)
        {
            fail(tr("This name is reserved or contains characters that cannot be used in a file name."));
            return;
        }
    QString dir;
    for (const auto &step : steps.first(steps.size() - 1))
    {
        const auto next = dir.isEmpty() ? step : dir + '/' + step;
        dir = files.isFolder(next) ? next : newFolder(dir, step);
        if (dir.isEmpty())
            return;
    }
    if (!createNote(dir, steps.last()).isEmpty())
        emit startWriting();
}
