// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"

class Calendar : public Workspace
{
  public:
    Calendar() : Workspace(false) {}
    QDate date{2026, 12, 31};
    QDate today() const override { return date; }
};

class QuickOpenTest : public QObject
{
    Q_OBJECT

    static QStringList paths(QuickOpen *model)
    {
        QStringList list;
        for (int i = 0; i < model->rowCount(); ++i)
            list << model->index(i).data(QuickOpen::Path).toString();
        return list;
    }

  private slots:
    void quickOpenSharesPathsWithTheTree()
    {
        Folder f;
        f.write("Görüş.md");
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        auto *q = w.quickOpen();
        q->setQuery("gorus");
        const auto path = q->index(0).data(QuickOpen::Path).toString();
        QCOMPARE(path, "Görüş.md");
        QVERIFY(path.isSharedWith(w.tree()->pathAt(0)));
    }

    void ranking()
    {
        Folder f;
        for (auto name : {"My plan", "Plan B", "Plan A", "Zehin/Plan", "Replant", "Planet"})
            f.write(QString(name) + ".md");
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("Plan B.md"));
        QVERIFY(w.tabs()->open("Replant.md"));
        auto *q = w.quickOpen();
        q->setQuery("plan");
        QCOMPARE(paths(q), (QStringList{"Zehin/Plan.md", "Plan B.md", "Plan A.md", "Planet.md",
                                        "My plan.md", "Replant.md"}));
        for (auto query : {"zeh pl", "pl ZEH"})
        {
            q->setQuery(query);
            QCOMPARE(q->rowCount(), 2);
            QCOMPARE(q->index(0).data(QuickOpen::Path), "Zehin/Plan.md");
            QCOMPARE(q->index(0).data(QuickOpen::Marks).toList(), (QVariantList{0, 2}));
            QCOMPARE(q->index(0).data(QuickOpen::FolderMarks).toList(), (QVariantList{0, 3}));
            QVERIFY(q->index(1).data(QuickOpen::IsNew).toBool());
        }
        q->setQuery("Zehin/PLAN.md");
        QCOMPARE(q->rowCount(), 1);
        QVERIFY(q->choose(0, false));
        QCOMPARE(w.tabs()->path(), "Zehin/Plan.md");
        QCOMPARE(w.tabs()->rowCount(), 2);
        QVERIFY(!q->choose(-1, true));
        QVERIFY(!q->choose(1, true));
    }

    void letters()
    {
        Folder f;
        f.write("Şəki/😄 Işıq öğçə.md");
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        auto *q = w.quickOpen();
        q->setQuery("ogce ISIQ seki");
        auto row = q->index(0);
        QCOMPARE(row.data(QuickOpen::Folder), "Şəki");
        QCOMPARE(row.data(QuickOpen::Title), "😄 Işıq öğçə");
        QCOMPARE(row.data(QuickOpen::Marks).toList(), (QVariantList{3, 7, 8, 14}));
        QCOMPARE(row.data(QuickOpen::FolderMarks).toList(), (QVariantList{0, 4}));
        q->setQuery("😄 İşıq öğçə");
        QCOMPARE(q->rowCount(), 1);
        QVERIFY(!q->index(0).data(QuickOpen::IsNew).toBool());
    }

    void partOfOneLetter()
    {
        Folder f;
        f.write("가.md");
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        auto *q = w.quickOpen();
        q->setQuery("\u1161"); // The second part of 가.
        QCOMPARE(q->index(0).data(QuickOpen::Marks).toList(), (QVariantList{0, 1}));
    }

    void recent()
    {
        Folder f;
        for (auto path : {"A.md", "B.md", "Old/C.md", "Old/D.md", "New/E.md"})
            f.write(path);
        {
            Workspace w(false);
            QVERIFY(w.openFolder(f.url()));
            for (auto path : {"A.md", "B.md", "Old/C.md", "Old/D.md", "B.md"})
                QVERIFY(w.tabs()->open(path));
            QVERIFY(w.tabs()->close(w.tabs()->indexOf("Old/C.md")));
            QVERIFY(w.rename("Old", "Work"));
            QVERIFY(w.rename("Work/C.md", "See"));
            QVERIFY(w.move("Work/See.md", "New"));
            QCOMPARE(paths(w.quickOpen()), (QStringList{"Work/D.md", "New/See.md", "A.md"}));
            QVERIFY(w.trash("Work"));
            QCOMPARE(paths(w.quickOpen()), (QStringList{"New/See.md", "A.md"}));
        }
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        QCOMPARE(w.tabs()->path(), "B.md");
        QCOMPARE(paths(w.quickOpen()), (QStringList{"New/See.md", "A.md"}));
        QVERIFY(w.tabs()->close(w.tabs()->indexOf("A.md")));
        QVERIFY(QFile::remove(f.file("A.md")));
        w.refresh();
        QCOMPARE(paths(w.quickOpen()), (QStringList{"New/See.md"}));
        Folder other;
        other.write("New/See.md");
        QVERIFY(w.openFolder(other.url()));
        QVERIFY(paths(w.quickOpen()).isEmpty());
    }

    void create()
    {
        Folder f;
        f.write("Old/First.md");
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("Old/First.md"));
        auto *q = w.quickOpen();
        QSignalSpy writing(&w, &Workspace::startWriting);
        q->setQuery("Səhər/İş/Plan.md");
        QCOMPARE(q->index(0).data(QuickOpen::Folder), "Səhər/İş");
        QCOMPARE(q->index(0).data(QuickOpen::Title), "Plan");
        QVERIFY(q->choose(0, false));
        QCOMPARE(w.tabs()->rowCount(), 1);
        QCOMPARE(w.tabs()->path(), "Səhər/İş/Plan.md");
        QCOMPARE(writing.count(), 1);
        q->setQuery("Next");
        QVERIFY(q->choose(0, true));
        QCOMPARE(w.tabs()->path(), "Səhər/İş/Next.md");
        QCOMPARE(w.tabs()->rowCount(), 2);
        w.settings()->setProperty("beside", false);
        q->setQuery("Root");
        QVERIFY(q->choose(0, true));
        QCOMPARE(w.tabs()->path(), "Root.md");
        for (auto name : {"../Out", "Bad/CON", "Bad/..", "Bad/Bad?"})
        {
            q->setQuery(name);
            QVERIFY(!q->choose(q->rowCount() - 1, true));
            QVERIFY(!w.error().isEmpty());
        }
        QVERIFY(!QFile::exists(f.file("Bad")));
        w.settings()->reset();
    }

    void midnight()
    {
        Folder f;
        Calendar w;
        QVERIFY(w.openFolder(f.url()));
        const QByteArray text = "untouched\r\n\r\n";
        f.write("Daily/2026-12-31.md", text);
        QSignalSpy writing(&w, &Workspace::startWriting);
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "Daily/2026-12-31.md");
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->rowCount(), 1);
        QCOMPARE(f.read("Daily/2026-12-31.md"), text);
        w.date = w.date.addDays(1);
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "Daily/2027-01-01.md");
        QCOMPARE(writing.count(), 3);
        QCOMPARE(QDir(f.file("Daily")).entryList(QDir::Files).size(), 2);
    }

    void obsidian()
    {
        Folder f;
        const auto config = ".obsidian/daily-notes.json";
        const QByteArray json = R"({"folder":"Günlər","format":"YYYY/MM/[Day DD] YYYY-MM-DD"})";
        f.write(config, json);
        {
            Calendar w;
            QVERIFY(w.openFolder(f.url()));
            QVERIFY(w.openDaily());
            QCOMPARE(w.tabs()->path(), "Günlər/2026/12/Day DD 2026-12-31.md");
            QCOMPARE(f.read(config), json);
            QVERIFY(w.setDaily("Notes", w.dailyFormat()));
            f.write(config, R"({"folder":"Other","format":"[X] D-M-YY"})");
            QVERIFY(w.openDaily());
            QCOMPARE(w.tabs()->path(), "Notes/X 31-12-26.md");
            QVERIFY(w.setDaily("", "YYYYMMDD"));
        }
        Calendar w;
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "20261231.md");
        w.resetDaily();
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "Other/X 31-12-26.md");
        f.write(config, "{broken");
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "Daily/2026-12-31.md");
        QCOMPARE(f.read(config), "{broken");
    }

    void languageAndNames()
    {
        Folder f;
        Calendar w;
        QVERIFY(w.openFolder(f.url()));
        w.settings()->setProperty("language", "az");
        QVERIFY(w.setDaily("Ay", "MMMM/DD dddd"));
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "Ay/dekabr/31 cümə axşamı.md");
        w.settings()->setProperty("language", "en");
        QVERIFY(w.openDaily());
        QCOMPARE(w.tabs()->path(), "Ay/December/31 Thursday.md");
        w.date = QDate(2027, 1, 1);
        QCOMPARE(w.dailyPreview("Days", "GGGG/[W]WW/E Do MMM")["path"],
                 "Days/2026/W53/5 1st Jan.md");
        QCOMPARE(w.dailyPreview("", "YYYY/DDD DDDD [D]")["path"], "2027/1 001 D.md");
        for (auto format : {"YYYY/../DD", "[CON]", "HH:mm", "", "YYYY/", "D\nD"})
        {
            QVERIFY(!w.setDaily("Bad", format));
            QVERIFY(!w.error().isEmpty());
            QCOMPARE(w.dailyFormat(), "MMMM/DD dddd");
        }
        QVERIFY(!w.setDaily(".obsidian", "DD"));
        QVERIFY(!w.setDaily("Bad", QString(260, 'x')));
        QTemporaryDir outside;
        QVERIFY(makeLink(outside.path(), f.file("Away")));
        QVERIFY(w.setDaily("Away", "YYYY"));
        QVERIFY(!w.openDaily());
        QVERIFY(!QFileInfo::exists(outside.filePath("2026.md")));
        w.settings()->reset();
    }

    void timing()
    {
        if (!qEnvironmentVariableIsSet("ZEHIN_TIME_QUICK"))
            QSKIP("Set ZEHIN_TIME_QUICK to measure quick open");
        Folder f;
        for (int i = 0; i < 10000; ++i)
            f.write(QString("Zehin %1/Plana əlavə %2.md").arg(i / 100).arg(i));
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        auto *model = w.quickOpen();
        QList<double> times;
        for (int run = 0; run < 10; ++run)
        {
            QString query;
            for (auto letter : QString("zeh plan 1234"))
            {
                query += letter;
                QElapsedTimer timer;
                timer.start();
                model->setQuery(query);
                times.append(timer.nsecsElapsed() / 1.e6);
            }
            QCOMPARE(model->index(0).data(QuickOpen::Title), "Plana əlavə 1234");
        }
        std::sort(times.begin(), times.end());
        qInfo() << "Quick open in ms, median" << times[times.size() / 2]
                << "p95" << times[times.size() * 95 / 100] << "max" << times.last();
    }
};
QTEST_MAIN(QuickOpenTest)
#include "tst_quickopen.moc"
