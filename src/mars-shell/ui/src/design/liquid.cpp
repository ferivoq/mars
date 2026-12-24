#include "liquid.h"

#include <QQuickWindow>
#include <QRunnable>
#include <QSGTextureProvider>
#include <cmath>

#include "liquidtexture.h"

namespace {

constexpr double kLongestStepSeconds = 1.0 / 60;

liquid::Point pointOf(QPointF position)
{
    return {float(position.x()), float(position.y())};
}

}

class LiquidTextureProvider : public QSGTextureProvider
{
    Q_OBJECT
public:
    QSGTexture *texture() const override { return m_texture.get(); }

    void show(const liquid::Field &carried)
    {
        m_texture->show(carried);
        Q_EMIT textureChanged();
    }

private:
    std::unique_ptr<LiquidTexture> m_texture = std::make_unique<LiquidTexture>();
};

namespace {

class ProviderRelease : public QRunnable
{
public:
    explicit ProviderRelease(std::unique_ptr<LiquidTextureProvider> provider)
        : m_provider(std::move(provider))
    {
    }
    void run() override { m_provider.reset(); }

private:
    std::unique_ptr<LiquidTextureProvider> m_provider;
};

}

Liquid::Liquid(QQuickItem *parent) : QQuickItem(parent)
{
    setFlag(ItemHasContents);
}

Liquid::~Liquid()
{
    if (m_clock)
        m_clock->remove(this);
}

void Liquid::enter(QPointF hand)
{
    m_hand = hand;
    m_handBefore = hand;
}

void Liquid::stir(QPointF hand)
{
    if (hand == m_hand)
        return;
    m_hand = hand;
    start();
}

void Liquid::push(QPointF hand)
{
    m_sheet.push(pointOf(hand));
    start();
}

QSGTextureProvider *Liquid::textureProvider() const
{
    if (!m_provider) {
        m_provider = std::make_unique<LiquidTextureProvider>();
        m_provider->show(m_sheet.carried());
    }
    return m_provider.get();
}

void Liquid::start()
{
    FrameClock *clock = FrameClock::of(window());
    if (clock == m_clock && clock)
        return;
    if (m_clock)
        m_clock->remove(this);
    m_clock = clock;
    if (m_clock)
        m_clock->add(this);
    else
        rest();
}

void Liquid::rest()
{
    m_handBefore = m_hand;
    m_clock = nullptr;
    m_sheet.settle();
    update();
}

bool Liquid::advance(double dt)
{
    if (dt <= 0)
        return true;
    const int steps = int(std::ceil(dt / kLongestStepSeconds));
    const QPointF stride = (m_hand - m_handBefore) / steps;
    for (int i = 0; i < steps; ++i) {
        m_sheet.step(pointOf(m_handBefore), pointOf(m_handBefore + stride), float(dt / steps));
        m_handBefore += stride;
    }
    m_handBefore = m_hand;
    if (m_sheet.still()) {
        rest();
        return false;
    }
    update();
    return true;
}

bool Liquid::finish()
{
    rest();
    return true;
}

void Liquid::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    if (!now.isEmpty())
        m_sheet.resize(float(now.width()), float(now.height()));
}

void Liquid::releaseResources()
{
    if (m_provider)
        window()->scheduleRenderJob(new ProviderRelease(std::move(m_provider)),
                                    QQuickWindow::BeforeSynchronizingStage);
}

void Liquid::invalidateSceneGraph()
{
    m_provider.reset();
}

QSGNode *Liquid::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    if (m_provider)
        m_provider->show(m_sheet.carried());
    return old;
}

#include "liquid.moc"
