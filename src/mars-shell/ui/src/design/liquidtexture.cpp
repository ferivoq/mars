#include "liquidtexture.h"

#include <rhi/qrhi.h>

LiquidTexture::LiquidTexture() {
    setFiltering(QSGTexture::Linear);
    setHorizontalWrapMode(QSGTexture::ClampToEdge);
    setVerticalWrapMode(QSGTexture::ClampToEdge);
}

LiquidTexture::~LiquidTexture() = default;

void LiquidTexture::show(const liquid::Field &carried) {
    for (int cell = 0; cell < liquid::kCells; ++cell) {
        m_texels[cell * kChannels] = qfloat16(carried.x[cell]);
        m_texels[cell * kChannels + 1] = qfloat16(carried.y[cell]);
    }
    m_changed = true;
}

qint64 LiquidTexture::comparisonKey() const {
    return qint64(reinterpret_cast<quintptr>(this));
}

QRhiTexture *LiquidTexture::rhiTexture() const {
    return m_texture.get();
}

void LiquidTexture::commitTextureOperations(QRhi *rhi, QRhiResourceUpdateBatch *updates) {
    if (!m_texture) {
        m_texture.reset(rhi->newTexture(QRhiTexture::RGBA16F, textureSize()));
        if (!m_texture->create()) {
            m_texture.reset();
            return;
        }
    }
    if (!m_changed)
        return;
    const QRhiTextureSubresourceUploadDescription texels(m_texels.data(), sizeof m_texels);
    updates->uploadTexture(m_texture.get(), QRhiTextureUploadEntry(0, 0, texels));
    m_changed = false;
}
