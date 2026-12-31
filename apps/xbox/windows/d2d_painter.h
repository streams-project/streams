// Direct2D 1.1 + DirectWrite + WIC + DXGI swap-chain painter for `streams::scene::Frame`.
//
// Consumes the platform-free 1920x1080 reference command list built by `apps/xbox/scene/` and
// renders it directly onto a UWP `CoreWindow` swap chain at feature level 11.0 (Xbox app tier).
//
// NOTE: Written against Microsoft's Direct2D / DirectWrite / WIC / C++/WinRT documentation.
// Not compiled on macOS (no Windows SDK headers here); intended to compile cleanly with MSVC x64
// and Windows SDK 10.0.19041+ via `apps/xbox/windows/CMakeLists.txt`.
#ifndef STREAMS_XBOX_WINDOWS_D2D_PAINTER_H
#define STREAMS_XBOX_WINDOWS_D2D_PAINTER_H

#include <cstdint>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

#include <d2d1_1.h>
#include <d3d11_4.h>
#include <dwrite_3.h>
#include <dxgi1_3.h>
#include <wincodec.h>
#include <wrl/client.h>

#include "../scene/icons.h"
#include "../scene/scene.h"

namespace streams::xbox {

class D2DPainter {
public:
    D2DPainter() = default;
    ~D2DPainter() = default;

    D2DPainter(const D2DPainter &) = delete;
    D2DPainter &operator=(const D2DPainter &) = delete;

    // Creates D3D11 (feature level 11.0), Direct2D 1.1, DirectWrite, WIC, and the DXGI swap chain
    // attached to the UWP CoreWindow (`IUnknown *core_window`).
    HRESULT initialize(IUnknown *core_window, std::uint32_t width, std::uint32_t height);

    // Resizes the swap chain and updates the 1920x1080 reference scale transform.
    HRESULT resize(std::uint32_t width, std::uint32_t height);

    // Uploads encoded PNG/JPEG/WebP image bytes decoded via WIC into the GPU bitmap cache keyed
    // by `url`. Safe to call from the UI thread when `HttpPort::fetchImageBytes` completes.
    bool hasBitmap(const std::string &url) const { return bitmap_cache_.contains(url); }
    void setArtworkOrigin(std::string origin) { artwork_origin_ = std::move(origin); }
    HRESULT uploadBitmap(const std::string &url, const std::uint8_t *bytes, std::size_t size);
    void clearBitmapCache();

    // Renders an optional video frame underneath the UI (from `MediaPlayer` frame-server mode),
    // then replays every draw command in `frame` and presents the swap chain.
    HRESULT paint(const streams::scene::Frame &frame, ID3D11Texture2D *video_surface = nullptr,
                  ID3D11Texture2D *subtitle_surface = nullptr);

    // Mandatory UWP / Xbox suspend trim (`IDXGIDevice3::Trim` after `ClearState`):
    // https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_3/nf-dxgi1_3-idxgidevice3-trim
    void trim();

    ID3D11Device *d3dDevice() const { return d3d_device_.Get(); }

private:
    HRESULT createDeviceResources();
    HRESULT createWindowSizeResources(IUnknown *core_window, std::uint32_t width,
                                      std::uint32_t height);
    HRESULT bindBackBuffer();

    ID2D1PathGeometry *iconGeometry(streams::scene::IconId id);
    IDWriteTextFormat *textFormat(float font_size, streams::scene::Weight weight);

    void drawFillRect(const streams::scene::Command &c);
    void drawStrokeRect(const streams::scene::Command &c);
    void drawLinearGradient(const streams::scene::Frame &frame, const streams::scene::Command &c);
    void drawPicture(const streams::scene::Frame &frame, const streams::scene::Command &c);
    void drawBrandMark(streams::scene::Rect rect);
    void drawText(const streams::scene::Frame &frame, const streams::scene::Command &c);
    void drawIcon(const streams::scene::Command &c);
    void drawTicket(const streams::scene::Frame &frame, const streams::scene::Command &c);

    static D2D1_COLOR_F toColor(std::uint32_t argb);
    static D2D1_RECT_F toRect(streams::scene::Rect r);
    static DWRITE_FONT_WEIGHT toWeight(streams::scene::Weight w);

    Microsoft::WRL::ComPtr<ID3D11Device> d3d_device_;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> d3d_context_;
    Microsoft::WRL::ComPtr<ID2D1Factory1> d2d_factory_;
    Microsoft::WRL::ComPtr<ID2D1Device> d2d_device_;
    Microsoft::WRL::ComPtr<ID2D1DeviceContext> d2d_ctx_;
    Microsoft::WRL::ComPtr<IDWriteFactory> dwrite_;
    Microsoft::WRL::ComPtr<IDWriteFontCollection1> custom_fonts_;
    std::wstring font_family_ = L"Segoe UI";
    Microsoft::WRL::ComPtr<IWICImagingFactory2> wic_;
    Microsoft::WRL::ComPtr<IDXGISwapChain1> swap_chain_;
    Microsoft::WRL::ComPtr<ID2D1Bitmap1> target_bitmap_;
    Microsoft::WRL::ComPtr<ID2D1SolidColorBrush> solid_brush_;

    IUnknown *core_window_ = nullptr; // Non-owning; owned by UWP CoreWindow
    std::uint32_t width_ = 1920;
    std::uint32_t height_ = 1080;

    // Tracks whether each active PushClip used a rounded layer (true) or axis-aligned clip (false).
    std::vector<bool> clip_is_layer_;

    std::unordered_map<std::uint8_t, Microsoft::WRL::ComPtr<ID2D1PathGeometry>> icon_cache_;
    std::vector<Microsoft::WRL::ComPtr<ID2D1PathGeometry>> brand_mark_cache_;
    std::unordered_map<std::uint64_t, Microsoft::WRL::ComPtr<IDWriteTextFormat>> format_cache_;
    std::string artwork_origin_;
    streams::app::ArtworkCache<Microsoft::WRL::ComPtr<ID2D1Bitmap>> bitmap_cache_{192};
};

} // namespace streams::xbox

#endif // STREAMS_XBOX_WINDOWS_D2D_PAINTER_H
