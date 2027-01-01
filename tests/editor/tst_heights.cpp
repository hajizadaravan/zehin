// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "heights.h"
#include <QtTest>
#include <random>

class HeightTest : public QObject
{
    Q_OBJECT
private slots:
    void sumsMatchBruteForce()
    {
        std::mt19937 random(121);
        std::vector<double> v(10, 14);
        Heights h;
        h.reset(v);
        for (int k = 0; k < 1000; ++k) {
            int i = random() % v.size();
            int n = random() % qMin<size_t>(7, v.size() - i + 1);
            std::vector<double> insert(1 + random() % 6, 1 + random() % 38);
            h.splice(i, n, insert);
            v.erase(v.begin() + i, v.begin() + i + n);
            v.insert(v.begin() + i, insert.begin(), insert.end());
            h.set(i, v[i] = 1 + random() % 40);
            double sum = 0;
            for (int j = 0; j < int(v.size()); ++j) {
                QCOMPARE(h.top(j), sum);
                QCOMPARE(h.at(sum + v[j] / 2), j);
                sum += v[j];
            }
            QCOMPARE(h.total(), sum);
        }
    }
};
QTEST_MAIN(HeightTest)
#include "tst_heights.moc"
