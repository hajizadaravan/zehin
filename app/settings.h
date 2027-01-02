// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QJsonObject>
#include <QObject>
#include <QQmlEngine>
#include <QTimer>

class Settings : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString startup MEMBER startup NOTIFY changed)
    Q_PROPERTY(QString language MEMBER language NOTIFY changed)
    Q_PROPERTY(bool automaticUpdates MEMBER automaticUpdates NOTIFY changed)
    Q_PROPERTY(bool errorReports MEMBER errorReports NOTIFY changed)
    Q_PROPERTY(bool askAboutErrors MEMBER askAboutErrors NOTIFY changed)
    Q_PROPERTY(bool sameTab MEMBER sameTab NOTIFY changed)
    Q_PROPERTY(QString theme MEMBER theme NOTIFY changed)
    Q_PROPERTY(QString palette MEMBER palette NOTIFY changed)
    Q_PROPERTY(int density MEMBER density NOTIFY changed)
    Q_PROPERTY(bool sidebarShown MEMBER sidebarShown NOTIFY changed)
    Q_PROPERTY(int sidebarWidth MEMBER sidebarWidth NOTIFY changed)
    Q_PROPERTY(bool toolbar MEMBER toolbar NOTIFY changed)
    Q_PROPERTY(bool statusBar MEMBER statusBar NOTIFY changed)
    Q_PROPERTY(QString titleButtons MEMBER titleButtons NOTIFY changed)
    Q_PROPERTY(bool smoothScrolling MEMBER smoothScrolling NOTIFY changed)
    Q_PROPERTY(double scrollSpeed MEMBER scrollSpeed NOTIFY changed)
    Q_PROPERTY(QString animation MEMBER animation NOTIFY changed)
    Q_PROPERTY(QString mathFace MEMBER mathFace NOTIFY changed)
    Q_PROPERTY(bool mathFaces READ mathFaces CONSTANT)
    Q_PROPERTY(QString fontFamily MEMBER fontFamily NOTIFY changed)
    Q_PROPERTY(int bodySize MEMBER bodySize NOTIFY changed)
    Q_PROPERTY(double lineHeight MEMBER lineHeight NOTIFY changed)
    Q_PROPERTY(int lineWidth MEMBER lineWidth NOTIFY changed)
    Q_PROPERTY(int paragraphGap MEMBER paragraphGap NOTIFY changed)
    Q_PROPERTY(QString headings MEMBER headings NOTIFY changed)
    Q_PROPERTY(double codeSize MEMBER codeSize NOTIFY changed)
    Q_PROPERTY(QString markers MEMBER markers NOTIFY changed)
    Q_PROPERTY(bool closeBrackets MEMBER closeBrackets NOTIFY changed)
    Q_PROPERTY(int tabSize MEMBER tabSize NOTIFY changed)
    Q_PROPERTY(bool lineNumbers MEMBER lineNumbers NOTIFY changed)
    Q_PROPERTY(bool centerCursor MEMBER centerCursor NOTIFY changed)
    Q_PROPERTY(bool authorMarks MEMBER authorMarks NOTIFY changed)
    Q_PROPERTY(bool beside MEMBER beside NOTIFY changed)
    Q_PROPERTY(bool takeOutsideChanges MEMBER takeOutsideChanges NOTIFY changed)
    Q_PROPERTY(bool askBeforeDeleting MEMBER askBeforeDeleting NOTIFY changed)
    Q_PROPERTY(QVariantMap shortcuts READ shortcuts NOTIFY changed)
    Q_PROPERTY(QVariantList commands READ commands NOTIFY changed)
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(QString versionName READ versionName CONSTANT)
    Q_PROPERTY(QString licenses READ licenses CONSTANT)
  public:
    explicit Settings(QObject *parent);
    ~Settings() override;
    static Settings *create(QQmlEngine *engine, QJSEngine *);

    QVariantMap shortcuts() const { return keys; }

    QVariantList commands() const;
    QString version() const;
    // What people call it: 0.1 Alpha for 0.1.2701.93-alpha.
    static QString nameOf(const QString &version);
    QString versionName() const { return nameOf(version()); }
    static bool automaticUpdatesAllowed();
    QString licenses() const;
    bool mathFaces() const;
    Q_INVOKABLE void reset();
    Q_INVOKABLE QString assign(QString command, int key, int modifiers);
    Q_INVOKABLE bool isEditorShortcut(int key, int modifiers) const;
    Q_INVOKABLE void showSource();
    Q_INVOKABLE QString systemFont() const;

    // Error reports leave the computer without a question.
    bool sendsReports() const { return errorReports; }

    // After a crash, one question. A "no" ends the questions too.
    bool asksAboutErrors() const { return askAboutErrors; }

    bool startEmpty() const { return startup == "empty"; }

    QLocale locale() const { return language == "system" ? QLocale::system() : QLocale(language); }

    bool opensNewTab() const { return !sameTab; }

    bool newNoteBeside() const { return beside; }

    bool takeChanges() const { return takeOutsideChanges; }

  signals:
    void changed();
    void failed(QString reason);

  private:
    QString startup = "tabs";
    QString language = "system";
    bool automaticUpdates = false;
    bool errorReports = false;
    bool askAboutErrors = true;
    bool sameTab = false;
    QString theme = "system";
    QString palette = "ink";
    int density = 30;
    bool sidebarShown = true;
    int sidebarWidth = 236;
    bool toolbar = true;
    bool statusBar = true;
    QString titleButtons = "system";
    bool smoothScrolling = true;
    double scrollSpeed = 1;
    QString animation = "full";
    QString mathFace = "zehin";
    QString fontFamily = "archivo";
    int bodySize = 16;
    double lineHeight = 1.65;
    int lineWidth = 620;
    int paragraphGap = 6;
    QString headings = "wide";
    double codeSize = 13.5;
    QString markers = "cursor";
    bool closeBrackets = true;
    int tabSize = 2;
    bool lineNumbers = false;
    bool centerCursor = false;
    bool authorMarks = true;
    bool beside = true;
    bool takeOutsideChanges = true;
    bool askBeforeDeleting = false;
    QString path;
    QVariantMap keys;
    // The file, the settings of a new user, and what this window last knew
    // the file to say.
    QJsonObject document, defaults, written;
    QTimer pending;
    void save();
    void load(const QJsonObject &values);
    QJsonObject values() const;
};
