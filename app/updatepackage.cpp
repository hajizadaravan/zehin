// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "updatepackage.h"
#include <QDir>
#include <QFile>
#include <QXmlStreamReader>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QVersionNumber>
#if (defined(Q_OS_LINUX) || defined(Q_OS_WIN)) && defined(Q_PROCESSOR_X86_64)
#include <QCryptographicHash>
#include <QLockFile>
#include <QProcess>
#include <QSaveFile>
#include <openssl/evp.h>
#include <openssl/pem.h>
#ifdef Q_OS_WIN
#include <QCoreApplication>
#include <QSettings>
#else
#include <sys/stat.h>
#include <unistd.h>
#endif
#endif

namespace UpdatePackage
{
namespace
{
enum Stage { Alpha, Beta, Stable };
using Version = std::pair<QVersionNumber, Stage>;

std::optional<Version> parse(const QString &text)
{
    static const QRegularExpression pattern(
        QStringLiteral(R"(\A([0-9]{1,9}(?:\.[0-9]{1,9}){3})(-alpha|-beta)?\z)"));
    const auto match = pattern.match(text);
    if (!match.hasMatch())
        return {};
    const auto suffix = match.captured(2);
    return Version{QVersionNumber::fromString(match.captured(1)),
                   suffix.isEmpty() ? Stable : suffix == "-beta" ? Beta : Alpha};
}
} // namespace

std::optional<Release> latest(const QByteArray &data, const QString &current)
{
    const auto installed = parse(current);
    QXmlStreamReader xml(data);
    constexpr auto atom = u"http://www.w3.org/2005/Atom";
    if (!installed || !xml.readNextStartElement() || xml.name() != u"feed" ||
        xml.namespaceUri() != atom)
        return {};
    Release result;
    auto newest = *installed;
    const auto prefix = QStringLiteral(ZEHIN_SOURCE "/releases/tag/v");
    // GitHub publishes only public releases here. Take the stage from the
    // tag, never from the title or links in the release notes.
    while (xml.readNextStartElement())
    {
        if (xml.name() != u"entry" || xml.namespaceUri() != atom)
        {
            xml.skipCurrentElement();
            continue;
        }
        while (xml.readNextStartElement())
        {
            const auto attrs = xml.attributes();
            const bool link = xml.name() == u"link" && xml.namespaceUri() == atom &&
                              attrs.value("rel") == u"alternate";
            xml.skipCurrentElement();
            const auto url = attrs.value("href");
            if (!link || !url.startsWith(prefix))
                continue;
            const auto tag = url.sliced(prefix.size()).toString();
            const auto version = parse(tag);
            if (!version || version->second < installed->second)
                continue;
            result.published = true;
            if (*version > newest)
            {
                newest = *version;
                result.version = tag;
            }
        }
    }
    while (!xml.atEnd())
        xml.readNext();
    if (xml.hasError())
        return {};
    return result;
}

#if (defined(Q_OS_LINUX) || defined(Q_OS_WIN)) && defined(Q_PROCESSOR_X86_64)
namespace
{
bool verified(const QByteArray &pem, const QString &version, const QString &staged,
              const QByteArray &signature)
{
    QFile file(staged);
    QCryptographicHash digest(QCryptographicHash::Sha256);
    if (signature.size() != 64 || pem.isEmpty() || !file.open(QIODevice::ReadOnly) ||
        file.size() <= 0 || file.size() > maxBytes || !digest.addData(&file))
        return false;
    const auto hash = digest.result().toHex();
    const auto message = QByteArray(asset) + '\n' + version.toUtf8() + '\n' + hash + '\n';
    BIO *input = BIO_new_mem_buf(pem.constData(), int(pem.size()));
    if (!input)
        return false;
    EVP_PKEY *key = PEM_read_bio_PUBKEY(input, nullptr, nullptr, nullptr);
    BIO_free(input);
    EVP_MD_CTX *ctx = EVP_MD_CTX_new();
    const bool valid = key && ctx && EVP_PKEY_base_id(key) == EVP_PKEY_ED25519 &&
        EVP_DigestVerifyInit(ctx, nullptr, nullptr, nullptr, key) == 1 &&
        EVP_DigestVerify(ctx, reinterpret_cast<const unsigned char *>(signature.constData()),
                         signature.size(), reinterpret_cast<const unsigned char *>(message.constData()),
                         message.size()) == 1;
    EVP_MD_CTX_free(ctx);
    EVP_PKEY_free(key);
    return valid;
}

// A second window or a manual install may already have replaced the file.
bool stillRunning(const Target &target)
{
#ifdef Q_OS_WIN
    QSettings setup(R"(HKEY_CURRENT_USER\Software\Zehin\Installer)", QSettings::NativeFormat);
    return QFileInfo(setup.value("Executable").toString()) == QFileInfo(target.running);
#else
    struct stat path{}, running{};
    return ::lstat(QFile::encodeName(target.path).constData(), &path) == 0 &&
           ::stat(QFile::encodeName(target.running).constData(), &running) == 0 &&
           S_ISREG(path.st_mode) && path.st_uid == ::getuid() &&
           path.st_dev == running.st_dev && path.st_ino == running.st_ino;
#endif
}
} // namespace

Target localInstall()
{
#ifdef Q_OS_WIN
    // Only installations registered by Setup can be updated in place.
    const auto root = QDir::cleanPath(QCoreApplication::applicationDirPath() + "/..");
    Target target{root, QCoreApplication::applicationFilePath(), {}, {}};
#else
    Target target{QDir::homePath() + "/.local/bin/zehin", "/proc/self/exe",
                  QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) +
                      "/zehin/updates/previous/zehin", {}};
#endif
    QFile key(":/updates/zehin.pub");
    if (!stillRunning(target) || !key.open(QIODevice::ReadOnly))
        return {};
    target.publicKey = key.readAll();
    return target;
}

QString directory(const Target &target)
{
#ifdef Q_OS_WIN
    return target.path;
#else
    return QFileInfo(target.path).absolutePath();
#endif
}

QString launcher(const Target &target)
{
#ifdef Q_OS_WIN
    return target.path + "/zehin.exe";
#else
    return target.path;
#endif
}

Result install(const Target &target, const QString &version, const QString &staged,
               const QByteArray &signature)
{
    if (!verified(target.publicKey, version, staged, signature))
        return Result::Untrusted;
    const auto dir = directory(target);
    QLockFile lock(dir + "/.zehin-update.lock");
    if (!lock.tryLock())
        return Result::Failed;
    if (!stillRunning(target))
        return Result::Changed;

#ifdef Q_OS_WIN
    // Setup installs into a version-specific directory and the launcher opens
    // it from now on. Open windows continue using their original DLLs.
    const auto exitCode = QProcess::execute(staged,
        {"/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCLOSEAPPLICATIONS"});
    Target next = target;
    next.running = dir + '/' + version + "/zehin.exe";
    return exitCode == 0 && QFileInfo::exists(next.running) && stillRunning(next)
        ? Result::Installed : Result::Failed;
#else
    QFile next(staged);
    constexpr auto mode = QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner |
                          QFile::ReadGroup | QFile::ExeGroup | QFile::ReadOther | QFile::ExeOther;
    if (!next.open(QIODevice::ReadOnly) || !next.setPermissions(mode) || ::fsync(next.handle()) != 0)
        return Result::Failed;
    next.close();
    // Check the dynamic loader and the version before changing the launcher.
    QProcess probe;
    probe.start(next.fileName(), {"--version"});
    if (!probe.waitForFinished(5000) || probe.exitStatus() != QProcess::NormalExit ||
        probe.exitCode() != 0 || probe.readAllStandardOutput().trimmed() != "zehin " + version.toUtf8())
        return Result::Incompatible;

    QFile original(target.running);
    QSaveFile backup(target.backup);
    if (!QDir().mkpath(QFileInfo(target.backup).absolutePath()) ||
        QFileInfo(target.backup).isSymLink() || !original.open(QIODevice::ReadOnly) ||
        !backup.open(QIODevice::WriteOnly) || !backup.setPermissions(mode))
        return Result::Failed;
    while (!original.atEnd())
    {
        const auto chunk = original.read(128 * 1024);
        if (chunk.isEmpty() || backup.write(chunk) != chunk.size())
            return Result::Failed;
    }
    if (backup.size() != original.size() || !backup.commit())
        return Result::Failed;
    if (!stillRunning(target))
        return Result::Changed;
    if (::rename(QFile::encodeName(next.fileName()).constData(),
                 QFile::encodeName(target.path).constData()) != 0)
        return Result::Failed;
    return Result::Installed;
#endif
}
#else
Target localInstall() { return {}; }
QString directory(const Target &) { return {}; }
QString launcher(const Target &) { return {}; }
Result install(const Target &, const QString &, const QString &, const QByteArray &)
{
    return Result::Incompatible;
}
#endif
} // namespace UpdatePackage
