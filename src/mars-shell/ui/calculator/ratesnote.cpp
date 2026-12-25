#include "ratesnote.h"

#include <QLocale>

using namespace Qt::StringLiterals;

QString ratesNote(const QDate &rates, const QDate &today, bool monthFirst)
{
    if (!rates.isValid())
        return {};
    if (rates == today)
        return u"Rates from today"_s;
    const QString day = monthFirst ? u"MMM d"_s : u"d MMM"_s;
    const QString format =
        rates.year() == today.year() ? day : day + (monthFirst ? u", yyyy"_s : u" yyyy"_s);
    return u"Rates from "_s + QLocale().toString(rates, format);
}
