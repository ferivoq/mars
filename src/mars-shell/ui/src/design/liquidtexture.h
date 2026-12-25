#pragma once

#include <QSGTexture>
#include <QtCore/qfloat16.h>
#include <array>
#include <memory>

#include "motion/liquidmath.h"

class QRhiTexture;

class LiquidTexture : public QSGTexture
{
    Q_OBJECT
public:
    LiquidTexture();
    ~LiquidTexture() override;

    void show(const liquid::Field &carried);

    qint64 comparisonKey() const override;
    QRhiTexture *rhiTexture() const override;
    QSize textureSize() const override { return {liquid::kColumns, liquid::kRows}; }
    bool hasAlphaChannel() const override { return true; }
    bool hasMipmaps() const override { return false; }
    void commitTextureOperations(QRhi *rhi, QRhiResourceUpdateBatch *updates) override;

private:
    static constexpr int kChannels = 4;

    std::array<qfloat16, liquid::kCells * kChannels> m_texels{};
    std::unique_ptr<QRhiTexture> m_texture;
    bool m_changed = true;
};
