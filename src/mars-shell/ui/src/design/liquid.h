#pragma once

#include <QPointer>
#include <QQuickItem>
#include <QtQml/qqmlregistration.h>
#include <memory>

#include "motion/liquidmath.h"
#include "motion/spring.h"

class LiquidTextureProvider;

class Liquid : public QQuickItem, public Animated {
    Q_OBJECT
    QML_ELEMENT
public:
    explicit Liquid(QQuickItem *parent = nullptr);
    ~Liquid() override;

    Q_INVOKABLE void enter(QPointF hand);
    Q_INVOKABLE void stir(QPointF hand);
    Q_INVOKABLE void push(QPointF hand);

    bool isTextureProvider() const override { return true; }
    QSGTextureProvider *textureProvider() const override;

    bool advance(double dt) override;
    bool finish() override;

public Q_SLOTS:
    void invalidateSceneGraph();

protected:
    void geometryChange(const QRectF &now, const QRectF &before) override;
    void releaseResources() override;
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override;

private:
    void start();
    void rest();

    liquid::Sheet m_sheet;
    QPointF m_hand, m_handBefore;
    QPointer<FrameClock> m_clock;
    mutable std::unique_ptr<LiquidTextureProvider> m_provider;
};
