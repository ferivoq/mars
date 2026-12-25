#include "placehistory.h"

void PlaceHistory::note(const QVariantMap &seen, bool arrowed, bool moved)
{
    Place place{seen, arrowed};
    if (m_at < 0) {
        m_places.append(place);
        m_at = 0;
    } else if (moved && isMove(m_places.at(m_at), place)) {
        m_places.resize(m_at + 1);
        m_places.append(place);
        if (m_places.size() > kMostPlaces)
            m_places.removeFirst();
        m_at = m_places.size() - 1;
    } else {
        place.arrowed = arrowed && m_places.at(m_at).arrowed;
        m_places[m_at] = place;
    }
    refreshSteps();
}

bool PlaceHistory::isMove(const Place &from, const Place &to)
{
    const bool sameRunOfArrows = from.arrowed && to.arrowed && from.folder() == to.folder();
    if (from.name() == to.name() || sameRunOfArrows)
        return false;
    return to.folder().isEmpty() || from.folder() != to.folder() || from.chosen() != to.chosen();
}

qsizetype PlaceHistory::nextAt(int by) const
{
    if (m_at < 0 || by == 0)
        return -1;
    const int way = by < 0 ? -1 : 1;
    for (qsizetype at = m_at + way; at >= 0 && at < m_places.size(); at += way)
        if (m_places.at(at).name() != m_places.at(m_at).name())
            return at;
    return -1;
}

bool PlaceHistory::step(int by)
{
    const qsizetype next = nextAt(by);
    if (next < 0)
        return false;
    m_at = next;
    refreshSteps();
    return true;
}

QVariantMap PlaceHistory::current() const
{
    return m_at < 0 ? QVariantMap() : m_places.at(m_at).seen;
}

void PlaceHistory::clear()
{
    m_places.clear();
    m_at = -1;
    refreshSteps();
}

void PlaceHistory::refreshSteps()
{
    const bool back = nextAt(-1) >= 0;
    const bool forward = nextAt(1) >= 0;
    if (back != m_canGoBack) {
        m_canGoBack = back;
        Q_EMIT canGoBackChanged();
    }
    if (forward != m_canGoForward) {
        m_canGoForward = forward;
        Q_EMIT canGoForwardChanged();
    }
}
