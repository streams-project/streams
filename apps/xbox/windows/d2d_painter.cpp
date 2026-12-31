// Direct2D 1.1 + DirectWrite + WIC painter for `streams::scene::Frame`.
//
// Every primitive mirrors the macOS preview painter (`apps/xbox/preview/mac_painter.cpp`) and the
// Android TV reference surfaces in 1920x1080 reference space.
#include "d2d_painter.h"

#include "brand_shape.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdlib>
#include <string>

#include "../surfaces/remote/paint.h"

namespace streams::xbox {
namespace {

using Microsoft::WRL::ComPtr;
using namespace streams::scene;

constexpr float kPi = 3.14159265358979323846f;

std::wstring utf8ToWide(std::string_view utf8) {
    if (utf8.empty()) {
        return {};
    }
    const int needed = MultiByteToWideChar(CP_UTF8, 0, utf8.data(), static_cast<int>(utf8.size()),
                                           nullptr, 0);
    if (needed <= 0) {
        return {};
    }
    std::wstring out(static_cast<std::size_t>(needed), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, utf8.data(), static_cast<int>(utf8.size()), out.data(), needed);
    return out;
}

// Parses a 24x24 SVG path (`M/m/L/l/H/h/V/v/C/c/Q/q/A/a/Z/z`) into an `ID2D1PathGeometry`.
HRESULT buildSvgPathGeometry(ID2D1Factory1 *factory, std::string_view d,
                             ID2D1PathGeometry **out_geo) {
    ComPtr<ID2D1PathGeometry> geo;
    HRESULT hr = factory->CreatePathGeometry(&geo);
    if (FAILED(hr)) return hr;

    ComPtr<ID2D1GeometrySink> sink;
    hr = geo->Open(&sink);
    if (FAILED(hr)) return hr;
    sink->SetFillMode(D2D1_FILL_MODE_WINDING);

    const char *p = d.data();
    const char *end = d.data() + d.size();
    auto skipSep = [&]() {
        while (p < end && (std::isspace(static_cast<unsigned char>(*p)) || *p == ',')) ++p;
    };
    auto hasNumber = [&]() -> bool {
        skipSep();
        return p < end &&
               (std::isdigit(static_cast<unsigned char>(*p)) || *p == '+' || *p == '-' || *p == '.');
    };
    auto nextFloat = [&]() -> float {
        skipSep();
        char *after = nullptr;
        const float v = std::strtof(p, &after);
        if (after == p) return 0.0f;
        p = after;
        return v;
    };
    auto nextFlag = [&]() -> int {
        skipSep();
        if (p < end && (*p == '0' || *p == '1')) {
            return (*p++ == '1') ? 1 : 0;
        }
        return static_cast<int>(nextFloat()) != 0 ? 1 : 0;
    };

    char cmd = 0;
    float cx = 0.0f, cy = 0.0f;
    float sx = 0.0f, sy = 0.0f;
    bool figure_open = false;

    while (p < end) {
        skipSep();
        if (p >= end) break;
        if (std::isalpha(static_cast<unsigned char>(*p))) {
            cmd = *p++;
        } else if (cmd == 0) {
            break;
        }

        const bool rel = std::islower(static_cast<unsigned char>(cmd)) != 0;
        const char up = static_cast<char>(std::toupper(static_cast<unsigned char>(cmd)));

        if (up == 'Z') {
            if (figure_open) {
                sink->EndFigure(D2D1_FIGURE_END_CLOSED);
                figure_open = false;
            }
            cx = sx;
            cy = sy;
            continue;
        }

        if (up == 'M') {
            if (figure_open) {
                sink->EndFigure(D2D1_FIGURE_END_OPEN);
                figure_open = false;
            }
            float x = nextFloat();
            float y = nextFloat();
            if (rel) {
                x += cx;
                y += cy;
            }
            cx = sx = x;
            cy = sy = y;
            sink->BeginFigure(D2D1::Point2F(cx, cy), D2D1_FIGURE_BEGIN_FILLED);
            figure_open = true;
            cmd = rel ? 'l' : 'L';
            continue;
        }

        if (!figure_open) {
            sink->BeginFigure(D2D1::Point2F(cx, cy), D2D1_FIGURE_BEGIN_FILLED);
            figure_open = true;
        }

        if (up == 'L') {
            float x = nextFloat();
            float y = nextFloat();
            if (rel) {
                x += cx;
                y += cy;
            }
            cx = x;
            cy = y;
            sink->AddLine(D2D1::Point2F(cx, cy));
        } else if (up == 'H') {
            float x = nextFloat();
            if (rel) x += cx;
            cx = x;
            sink->AddLine(D2D1::Point2F(cx, cy));
        } else if (up == 'V') {
            float y = nextFloat();
            if (rel) y += cy;
            cy = y;
            sink->AddLine(D2D1::Point2F(cx, cy));
        } else if (up == 'C') {
            float x1 = nextFloat(), y1 = nextFloat();
            float x2 = nextFloat(), y2 = nextFloat();
            float x = nextFloat(), y = nextFloat();
            if (rel) {
                x1 += cx; y1 += cy;
                x2 += cx; y2 += cy;
                x += cx; y += cy;
            }
            sink->AddBezier(D2D1::BezierSegment(D2D1::Point2F(x1, y1), D2D1::Point2F(x2, y2),
                                                D2D1::Point2F(x, y)));
            cx = x;
            cy = y;
        } else if (up == 'Q') {
            float x1 = nextFloat(), y1 = nextFloat();
            float x = nextFloat(), y = nextFloat();
            if (rel) {
                x1 += cx; y1 += cy;
                x += cx; y += cy;
            }
            sink->AddQuadraticBezier(
                D2D1::QuadraticBezierSegment(D2D1::Point2F(x1, y1), D2D1::Point2F(x, y)));
            cx = x;
            cy = y;
        } else if (up == 'A') {
            const float rx = std::fabs(nextFloat());
            const float ry = std::fabs(nextFloat());
            const float rot = nextFloat();
            const int large_arc = nextFlag();
            const int sweep = nextFlag();
            float x = nextFloat();
            float y = nextFloat();
            if (rel) {
                x += cx;
                y += cy;
            }
            sink->AddArc(D2D1::ArcSegment(
                D2D1::Point2F(x, y), D2D1::SizeF(rx, ry), rot,
                sweep ? D2D1_SWEEP_DIRECTION_CLOCKWISE : D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                large_arc ? D2D1_ARC_SIZE_LARGE : D2D1_ARC_SIZE_SMALL));
            cx = x;
            cy = y;
        } else {
            break;
        }

        if (!hasNumber()) {
            // Next token is a command letter or end of string.
        }
    }

    if (figure_open) {
        sink->EndFigure(D2D1_FIGURE_END_OPEN);
    }
    hr = sink->Close();
    if (FAILED(hr)) return hr;
    *out_geo = geo.Detach();
    return S_OK;
}

// Builds a cinema-ticket notched silhouette matching `AgeTicket.kt` (`TicketPlate`).
HRESULT buildTicketGeometry(ID2D1Factory1 *factory, Rect r, ID2D1PathGeometry **out_geo) {
    ComPtr<ID2D1PathGeometry> geo;
    HRESULT hr = factory->CreatePathGeometry(&geo);
    if (FAILED(hr)) return hr;

    ComPtr<ID2D1GeometrySink> sink;
    hr = geo->Open(&sink);
    if (FAILED(hr)) return hr;

    const float cr = std::min(r.h * 0.18f, r.w * 0.18f);
    const float nr = r.h * 0.16f;
    const float mid_y = r.y + r.h * 0.5f;

    sink->BeginFigure(D2D1::Point2F(r.x + cr, r.y), D2D1_FIGURE_BEGIN_FILLED);
    // Top edge & top-right corner
    sink->AddLine(D2D1::Point2F(r.right() - cr, r.y));
    sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(r.right(), r.y + cr), D2D1::SizeF(cr, cr), 0.0f,
                                  D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    // Right edge into inward semicircle notch
    sink->AddLine(D2D1::Point2F(r.right(), mid_y - nr));
    sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(r.right(), mid_y + nr), D2D1::SizeF(nr, nr), 0.0f,
                                  D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    // Bottom-right corner
    sink->AddLine(D2D1::Point2F(r.right(), r.bottom() - cr));
    sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(r.right() - cr, r.bottom()), D2D1::SizeF(cr, cr),
                                  0.0f, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    // Bottom edge & bottom-left corner
    sink->AddLine(D2D1::Point2F(r.x + cr, r.bottom()));
    sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(r.x, r.bottom() - cr), D2D1::SizeF(cr, cr), 0.0f,
                                  D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    // Left edge into inward semicircle notch
    sink->AddLine(D2D1::Point2F(r.x, mid_y + nr));
    sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(r.x, mid_y - nr), D2D1::SizeF(nr, nr), 0.0f,
                                  D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    // Top-left corner
    sink->AddLine(D2D1::Point2F(r.x, r.y + cr));
    sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(r.x + cr, r.y), D2D1::SizeF(cr, cr), 0.0f,
                                  D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    sink->EndFigure(D2D1_FIGURE_END_CLOSED);

    hr = sink->Close();
    if (FAILED(hr)) return hr;
    *out_geo = geo.Detach();
    return S_OK;
}

} // namespace

HRESULT D2DPainter::initialize(IUnknown *core_window, std::uint32_t width, std::uint32_t height) {
    core_window_ = core_window;
    width_ = std::max<std::uint32_t>(1, width);
    height_ = std::max<std::uint32_t>(1, height);

    D2D1_FACTORY_OPTIONS opts{};
    HRESULT hr = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, __uuidof(ID2D1Factory1), &opts,
                                   &d2d_factory_);
    if (FAILED(hr)) return hr;

    hr = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                             reinterpret_cast<IUnknown **>(dwrite_.GetAddressOf()));
    if (FAILED(hr)) return hr;

    // Load the bundled Inter variable font from Assets\inter.ttf via DirectWrite 3 so Windows/Xbox
    // uses the same typeface as Android TV and the macOS proof host, falling back to Segoe UI if
    // the packaged asset is absent.
    ComPtr<IDWriteFactory5> dwrite5;
    if (SUCCEEDED(dwrite_.As(&dwrite5))) {
        ComPtr<IDWriteFontSetBuilder1> builder;
        ComPtr<IDWriteFontFile> font_file;
        if (SUCCEEDED(dwrite5->CreateFontSetBuilder(&builder)) &&
            SUCCEEDED(dwrite5->CreateFontFileReference(L"Assets\\inter.ttf", nullptr, &font_file)) &&
            SUCCEEDED(builder->AddFontFile(font_file.Get()))) {
            ComPtr<IDWriteFontSet> font_set;
            ComPtr<IDWriteFontCollection1> collection;
            if (SUCCEEDED(builder->CreateFontSet(&font_set)) &&
                SUCCEEDED(dwrite5->CreateFontCollectionFromFontSet(font_set.Get(), &collection))) {
                custom_fonts_ = std::move(collection);
                const std::wstring wanted = utf8ToWide(streams::paint::brand::font_body);
                if (!wanted.empty()) {
                    font_family_ = wanted;
                }
            }
        }
    }

    hr = CoCreateInstance(CLSID_WICImagingFactory2, nullptr, CLSCTX_INPROC_SERVER,
                          IID_PPV_ARGS(&wic_));
    if (FAILED(hr)) return hr;

    hr = createDeviceResources();
    if (FAILED(hr)) return hr;

    return createWindowSizeResources(core_window_, width_, height_);
}

HRESULT D2DPainter::createDeviceResources() {
    UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    const D3D_FEATURE_LEVEL levels[] = {
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
    };

    HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, levels,
                                   static_cast<UINT>(std::size(levels)), D3D11_SDK_VERSION,
                                   &d3d_device_, nullptr, &d3d_context_);
    if (FAILED(hr)) return hr;

    // MediaPlayer frame-server copies video frames from a Media Foundation worker thread while
    // Direct2D paints on the CoreWindow thread; enable D3D11 multithread protection per Microsoft
    // Learn (`Use MediaPlayer in frame-server mode`).
    ComPtr<ID3D11Multithread> multithread;
    if (SUCCEEDED(d3d_device_.As(&multithread))) {
        multithread->SetMultithreadProtected(TRUE);
    }

    ComPtr<IDXGIDevice> dxgi_device;
    hr = d3d_device_.As(&dxgi_device);
    if (FAILED(hr)) return hr;

    hr = d2d_factory_->CreateDevice(dxgi_device.Get(), &d2d_device_);
    if (FAILED(hr)) return hr;

    hr = d2d_device_->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, &d2d_ctx_);
    if (FAILED(hr)) return hr;

    hr = d2d_ctx_->CreateSolidColorBrush(D2D1::ColorF(D2D1::ColorF::White), &solid_brush_);
    return hr;
}

HRESULT D2DPainter::createWindowSizeResources(IUnknown *core_window, std::uint32_t width,
                                              std::uint32_t height) {
    width_ = std::max<std::uint32_t>(1, width);
    height_ = std::max<std::uint32_t>(1, height);

    d2d_ctx_->SetTarget(nullptr);
    target_bitmap_.Reset();

    if (swap_chain_) {
        HRESULT hr = swap_chain_->ResizeBuffers(2, width_, height_, DXGI_FORMAT_B8G8R8A8_UNORM, 0);
        if (hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET) {
            swap_chain_.Reset();
            bitmap_cache_.clear();
            hr = createDeviceResources();
            if (FAILED(hr)) return hr;
            return createWindowSizeResources(core_window, width_, height_);
        }
        if (FAILED(hr)) return hr;
    } else {
        ComPtr<IDXGIDevice2> dxgi_device;
        HRESULT hr = d3d_device_.As(&dxgi_device);
        if (FAILED(hr)) return hr;

        ComPtr<IDXGIAdapter> adapter;
        hr = dxgi_device->GetAdapter(&adapter);
        if (FAILED(hr)) return hr;

        ComPtr<IDXGIFactory2> factory;
        hr = adapter->GetParent(IID_PPV_ARGS(&factory));
        if (FAILED(hr)) return hr;

        DXGI_SWAP_CHAIN_DESC1 desc{};
        desc.Width = width_;
        desc.Height = height_;
        desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
        desc.SampleDesc.Count = 1;
        desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
        desc.BufferCount = 2;
        desc.Scaling = DXGI_SCALING_NONE;
        desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
        desc.AlphaMode = DXGI_ALPHA_MODE_IGNORE;

        hr = factory->CreateSwapChainForCoreWindow(d3d_device_.Get(), core_window, &desc, nullptr,
                                                   &swap_chain_);
        if (FAILED(hr)) return hr;
    }

    return bindBackBuffer();
}

HRESULT D2DPainter::bindBackBuffer() {
    ComPtr<IDXGISurface> back_buffer;
    HRESULT hr = swap_chain_->GetBuffer(0, IID_PPV_ARGS(&back_buffer));
    if (FAILED(hr)) return hr;

    const D2D1_BITMAP_PROPERTIES1 props = D2D1::BitmapProperties1(
        D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_IGNORE));

    hr = d2d_ctx_->CreateBitmapFromDxgiSurface(back_buffer.Get(), &props, &target_bitmap_);
    if (FAILED(hr)) return hr;

    d2d_ctx_->SetTarget(target_bitmap_.Get());
    d2d_ctx_->SetUnitMode(D2D1_UNIT_MODE_PIXELS);
    d2d_ctx_->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    return S_OK;
}

HRESULT D2DPainter::resize(std::uint32_t width, std::uint32_t height) {
    if (!core_window_) return E_UNEXPECTED;
    return createWindowSizeResources(core_window_, width, height);
}

HRESULT D2DPainter::uploadBitmap(const std::string &url, const std::uint8_t *bytes,
                                 std::size_t size) {
    if (!wic_ || !d2d_ctx_ || !bytes || size == 0) return E_INVALIDARG;

    ComPtr<IWICStream> stream;
    HRESULT hr = wic_->CreateStream(&stream);
    if (FAILED(hr)) return hr;

    hr = stream->InitializeFromMemory(const_cast<BYTE *>(bytes), static_cast<DWORD>(size));
    if (FAILED(hr)) return hr;

    ComPtr<IWICBitmapDecoder> decoder;
    hr = wic_->CreateDecoderFromStream(stream.Get(), nullptr, WICDecodeMetadataCacheOnLoad,
                                       &decoder);
    if (FAILED(hr)) return hr;

    ComPtr<IWICBitmapFrameDecode> frame;
    hr = decoder->GetFrame(0, &frame);
    if (FAILED(hr)) return hr;

    ComPtr<IWICFormatConverter> converter;
    hr = wic_->CreateFormatConverter(&converter);
    if (FAILED(hr)) return hr;

    hr = converter->Initialize(frame.Get(), GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone,
                               nullptr, 0.0, WICBitmapPaletteTypeCustom);
    if (FAILED(hr)) return hr;

    ComPtr<ID2D1Bitmap> bitmap;
    hr = d2d_ctx_->CreateBitmapFromWicBitmap(converter.Get(), nullptr, &bitmap);
    if (FAILED(hr)) return hr;

    // Keep cache bounded well within Xbox's 1 GB foreground app memory ceiling.
    bitmap_cache_.put(url, std::move(bitmap));
    return S_OK;
}

void D2DPainter::clearBitmapCache() { bitmap_cache_.clear(); }

void D2DPainter::trim() {
    if (d3d_context_) {
        d3d_context_->ClearState();
    }
    if (d3d_device_) {
        ComPtr<IDXGIDevice3> dxgi3;
        if (SUCCEEDED(d3d_device_.As(&dxgi3))) {
            dxgi3->Trim();
        }
    }
}

ID2D1PathGeometry *D2DPainter::iconGeometry(IconId id) {
    const auto key = static_cast<std::uint8_t>(id);
    if (auto it = icon_cache_.find(key); it != icon_cache_.end()) {
        return it->second.Get();
    }
    const std::string_view path = iconPath(id);
    if (path.empty()) return nullptr;
    ComPtr<ID2D1PathGeometry> geo;
    if (FAILED(buildSvgPathGeometry(d2d_factory_.Get(), path, &geo))) {
        return nullptr;
    }
    ID2D1PathGeometry *raw = geo.Get();
    icon_cache_.emplace(key, std::move(geo));
    return raw;
}

IDWriteTextFormat *D2DPainter::textFormat(float font_size, Weight weight) {
    const std::uint64_t key =
        (static_cast<std::uint64_t>(static_cast<std::uint32_t>(std::lround(font_size * 10.0f)))
         << 8) |
        static_cast<std::uint64_t>(weight);
    if (auto it = format_cache_.find(key); it != format_cache_.end()) {
        return it->second.Get();
    }
    ComPtr<IDWriteTextFormat> fmt;
    HRESULT hr = dwrite_->CreateTextFormat(font_family_.c_str(), custom_fonts_.Get(),
                                           toWeight(weight), DWRITE_FONT_STYLE_NORMAL,
                                           DWRITE_FONT_STRETCH_NORMAL, font_size, L"en-US", &fmt);
    if (FAILED(hr) && custom_fonts_) {
        hr = dwrite_->CreateTextFormat(L"Segoe UI", nullptr, toWeight(weight),
                                       DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL,
                                       font_size, L"en-US", &fmt);
    }
    if (FAILED(hr)) return nullptr;
    IDWriteTextFormat *raw = fmt.Get();
    format_cache_.emplace(key, std::move(fmt));
    return raw;
}

HRESULT D2DPainter::paint(const Frame &frame, ID3D11Texture2D *video_surface,
                          ID3D11Texture2D *subtitle_surface) {
    if (!d2d_ctx_ || !swap_chain_) return E_UNEXPECTED;

    clip_is_layer_.clear();
    d2d_ctx_->BeginDraw();

    // Scale 1920x1080 reference coordinates uniformly to the actual output panel.
    const float sx = static_cast<float>(width_) / static_cast<float>(paint::Ref::W);
    const float sy = static_cast<float>(height_) / static_cast<float>(paint::Ref::H);
    d2d_ctx_->SetTransform(D2D1::Matrix3x2F::Scale(sx, sy));
    d2d_ctx_->Clear(toColor(paint::Ink::BACK));

    // When `MediaPlayer` is active in frame-server mode, draw the decoded video surface beneath
    // the Direct2D player overlay.
    auto drawSurface = [&](ID3D11Texture2D *texture, D2D1_ALPHA_MODE alpha) {
        if (!texture) return;
        ComPtr<IDXGISurface> surface;
        if (FAILED(texture->QueryInterface(IID_PPV_ARGS(&surface)))) return;
        const auto props = D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_NONE,
            D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, alpha));
        ComPtr<ID2D1Bitmap1> bitmap;
        if (SUCCEEDED(d2d_ctx_->CreateBitmapFromDxgiSurface(surface.Get(), &props, &bitmap))) {
            d2d_ctx_->DrawBitmap(bitmap.Get(), toRect(CanvasRect));
        }
    };
    drawSurface(video_surface, D2D1_ALPHA_MODE_IGNORE);
    drawSurface(subtitle_surface, D2D1_ALPHA_MODE_PREMULTIPLIED);

    for (const Command &c : frame.commands()) {
        switch (c.kind) {
        case Kind::FillRect:
            if (!video_surface || c.role != Role::Background) drawFillRect(c);
            break;
        case Kind::StrokeRect:
            drawStrokeRect(c);
            break;
        case Kind::LinearGradient:
            drawLinearGradient(frame, c);
            break;
        case Kind::Picture:
            drawPicture(frame, c);
            break;
        case Kind::Text:
            drawText(frame, c);
            break;
        case Kind::Icon:
            drawIcon(c);
            break;
        case Kind::Ticket:
            drawTicket(frame, c);
            break;
        case Kind::PushClip:
            if (c.radius > 0.5f) {
                ComPtr<ID2D1RoundedRectangleGeometry> rr;
                if (SUCCEEDED(d2d_factory_->CreateRoundedRectangleGeometry(
                        D2D1::RoundedRect(toRect(c.rect), c.radius, c.radius), &rr))) {
                    d2d_ctx_->PushLayer(D2D1::LayerParameters1(toRect(c.rect), rr.Get()), nullptr);
                    clip_is_layer_.push_back(true);
                } else {
                    d2d_ctx_->PushAxisAlignedClip(toRect(c.rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    clip_is_layer_.push_back(false);
                }
            } else {
                d2d_ctx_->PushAxisAlignedClip(toRect(c.rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                clip_is_layer_.push_back(false);
            }
            break;
        case Kind::PopClip:
            if (!clip_is_layer_.empty()) {
                const bool was_layer = clip_is_layer_.back();
                clip_is_layer_.pop_back();
                if (was_layer) {
                    d2d_ctx_->PopLayer();
                } else {
                    d2d_ctx_->PopAxisAlignedClip();
                }
            }
            break;
        case Kind::PushOpacity:
            d2d_ctx_->PushLayer(
                D2D1::LayerParameters1(D2D1::InfiniteRect(), nullptr,
                                       D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                       D2D1::IdentityMatrix(), c.opacity),
                nullptr);
            break;
        case Kind::PopOpacity:
            d2d_ctx_->PopLayer();
            break;
        }
    }

    HRESULT hr = d2d_ctx_->EndDraw();
    if (hr == D2DERR_RECREATE_TARGET) {
        bitmap_cache_.clear();
        hr = createDeviceResources();
        if (SUCCEEDED(hr)) {
            hr = createWindowSizeResources(core_window_, width_, height_);
        }
        return SUCCEEDED(hr) ? S_FALSE : hr;
    }
    if (FAILED(hr)) return hr;

    hr = swap_chain_->Present(1, 0);
    if (hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET) {
        swap_chain_.Reset();
        bitmap_cache_.clear();
        hr = createDeviceResources();
        if (SUCCEEDED(hr)) {
            hr = createWindowSizeResources(core_window_, width_, height_);
        }
        return SUCCEEDED(hr) ? S_FALSE : hr;
    }
    return hr;
}

void D2DPainter::drawFillRect(const Command &c) {
    solid_brush_->SetColor(toColor(c.color));
    if (c.radius > 0.5f) {
        d2d_ctx_->FillRoundedRectangle(D2D1::RoundedRect(toRect(c.rect), c.radius, c.radius),
                                       solid_brush_.Get());
    } else {
        d2d_ctx_->FillRectangle(toRect(c.rect), solid_brush_.Get());
    }
}

void D2DPainter::drawStrokeRect(const Command &c) {
    solid_brush_->SetColor(toColor(c.color));
    if (c.radius > 0.5f) {
        d2d_ctx_->DrawRoundedRectangle(D2D1::RoundedRect(toRect(c.rect), c.radius, c.radius),
                                       solid_brush_.Get(), c.stroke_width);
    } else {
        d2d_ctx_->DrawRectangle(toRect(c.rect), solid_brush_.Get(), c.stroke_width);
    }
}

void D2DPainter::drawLinearGradient(const Frame &frame, const Command &c) {
    if (c.stop_count < 2) return;
    std::vector<D2D1_GRADIENT_STOP> stops;
    stops.reserve(c.stop_count);
    for (std::uint32_t i = 0; i < c.stop_count; ++i) {
        const GradientStop &s = frame.stops()[c.stop_offset + i];
        stops.push_back({s.offset, toColor(s.color)});
    }
    ComPtr<ID2D1GradientStopCollection> coll;
    if (FAILED(d2d_ctx_->CreateGradientStopCollection(stops.data(), c.stop_count, &coll))) return;

    const D2D1_POINT_2F p0 = D2D1::Point2F(c.rect.x + c.x0 * c.rect.w, c.rect.y + c.y0 * c.rect.h);
    const D2D1_POINT_2F p1 = D2D1::Point2F(c.rect.x + c.x1 * c.rect.w, c.rect.y + c.y1 * c.rect.h);
    ComPtr<ID2D1LinearGradientBrush> brush;
    if (FAILED(d2d_ctx_->CreateLinearGradientBrush(D2D1::LinearGradientBrushProperties(p0, p1),
                                                   coll.Get(), &brush))) {
        return;
    }

    if (c.radius > 0.5f) {
        d2d_ctx_->FillRoundedRectangle(D2D1::RoundedRect(toRect(c.rect), c.radius, c.radius),
                                       brush.Get());
    } else {
        d2d_ctx_->FillRectangle(toRect(c.rect), brush.Get());
    }
}

void D2DPainter::drawPicture(const Frame &frame, const Command &c) {
    const auto url = streams::app::artworkUrl(frame.view(c.span), artwork_origin_);
    const auto *cached = url.empty() ? nullptr : bitmap_cache_.use(url);
    ID2D1Bitmap *bmp = cached ? cached->Get() : nullptr;

    if (!bmp) {
        if (c.role == Role::BrandMark) {
            drawBrandMark(c.rect);
            return;
        }
        if (c.secondary_color != 0) {
            solid_brush_->SetColor(toColor(c.secondary_color));
            if (c.radius > 0.5f) {
                d2d_ctx_->FillRoundedRectangle(
                    D2D1::RoundedRect(toRect(c.rect), c.radius, c.radius), solid_brush_.Get());
            } else {
                d2d_ctx_->FillRectangle(toRect(c.rect), solid_brush_.Get());
            }
        }
        return;
    }

    const D2D1_SIZE_F sz = bmp->GetSize();
    if (sz.width <= 0.0f || sz.height <= 0.0f) return;

    D2D1_RECT_F src = D2D1::RectF(0.0f, 0.0f, sz.width, sz.height);
    D2D1_RECT_F dst = toRect(c.rect);

    const float src_aspect = sz.width / sz.height;
    const float dst_aspect = c.rect.w / std::max(1.0f, c.rect.h);
    if (c.crop == Crop::Cover) {
        if (src_aspect > dst_aspect) {
            const float keep_w = sz.height * dst_aspect;
            const float dx = (sz.width - keep_w) * 0.5f;
            src.left = dx;
            src.right = dx + keep_w;
        } else {
            const float keep_h = sz.width / dst_aspect;
            const float dy = (sz.height - keep_h) * 0.5f;
            src.top = dy;
            src.bottom = dy + keep_h;
        }
    } else {
        if (src_aspect > dst_aspect) {
            const float fit_h = c.rect.w / src_aspect;
            dst.top = c.rect.y + (c.rect.h - fit_h) * 0.5f;
            dst.bottom = dst.top + fit_h;
        } else {
            const float fit_w = c.rect.h * src_aspect;
            dst.left = c.rect.x + (c.rect.w - fit_w) * 0.5f;
            dst.right = dst.left + fit_w;
        }
    }

    bool pushed = false;
    if (c.radius > 0.5f) {
        ComPtr<ID2D1RoundedRectangleGeometry> rr;
        if (SUCCEEDED(d2d_factory_->CreateRoundedRectangleGeometry(
                D2D1::RoundedRect(toRect(c.rect), c.radius, c.radius), &rr))) {
            d2d_ctx_->PushLayer(D2D1::LayerParameters1(toRect(c.rect), rr.Get()), nullptr);
            pushed = true;
        }
    }
    d2d_ctx_->DrawBitmap(bmp, dst, c.opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, src);
    if (pushed) {
        d2d_ctx_->PopLayer();
    }
}

void D2DPainter::drawBrandMark(Rect rect) {
    namespace bm = streams::paint::brand_mark;
    if constexpr (bm::kLayerCount == 0) {
        (void)rect;
        return;
    } else {
    if (brand_mark_cache_.empty()) {
        brand_mark_cache_.resize(bm::kLayerCount);
        for (std::size_t i = 0; i < bm::kLayerCount; ++i) {
            ComPtr<ID2D1PathGeometry> geo;
            if (SUCCEEDED(buildSvgPathGeometry(d2d_factory_.Get(), bm::kLayers[i].path, &geo))) {
                brand_mark_cache_[i] = std::move(geo);
            }
        }
    }

    const float sx = rect.w / std::max(1.0f, bm::viewbox_w);
    const float sy = rect.h / std::max(1.0f, bm::viewbox_h);
    const float scale = std::min(sx, sy);
    const float dx = rect.x + (rect.w - bm::viewbox_w * scale) * 0.5f;
    const float dy = rect.y + (rect.h - bm::viewbox_h * scale) * 0.5f;

    D2D1_MATRIX_3X2_F saved;
    d2d_ctx_->GetTransform(&saved);
    const D2D1::Matrix3x2F local =
        D2D1::Matrix3x2F::Scale(scale, scale) * D2D1::Matrix3x2F::Translation(dx, dy);
    d2d_ctx_->SetTransform(local * saved);

    for (std::size_t i = 0; i < bm::kLayerCount; ++i) {
        ID2D1PathGeometry *geo = brand_mark_cache_[i].Get();
        const auto &layer = bm::kLayers[i];
        if (!geo || layer.stop_count < 2) continue;

        std::vector<D2D1_GRADIENT_STOP> stops;
        stops.reserve(layer.stop_count);
        for (std::size_t s = 0; s < layer.stop_count; ++s) {
            stops.push_back({layer.stops[s].offset, toColor(layer.stops[s].color)});
        }
        ComPtr<ID2D1GradientStopCollection> coll;
        if (FAILED(d2d_ctx_->CreateGradientStopCollection(
                stops.data(), static_cast<UINT32>(stops.size()), &coll))) {
            continue;
        }
        ComPtr<ID2D1LinearGradientBrush> brush;
        if (SUCCEEDED(d2d_ctx_->CreateLinearGradientBrush(
                D2D1::LinearGradientBrushProperties(D2D1::Point2F(layer.x1, layer.y1),
                                                    D2D1::Point2F(layer.x2, layer.y2)),
                coll.Get(), &brush))) {
            d2d_ctx_->FillGeometry(geo, brush.Get());
        }
    }

    d2d_ctx_->SetTransform(saved);
    }
}

void D2DPainter::drawText(const Frame &frame, const Command &c) {
    const std::string_view utf8 = frame.view(c.span);
    if (utf8.empty()) return;

    IDWriteTextFormat *fmt = textFormat(c.font_size, c.weight);
    if (!fmt) return;

    const std::wstring wide = utf8ToWide(utf8);
    if (wide.empty()) return;

    ComPtr<IDWriteTextLayout> layout;
    HRESULT hr = dwrite_->CreateTextLayout(wide.data(), static_cast<UINT32>(wide.size()), fmt,
                                           std::max(1.0f, c.rect.w), std::max(1.0f, c.rect.h),
                                           &layout);
    if (FAILED(hr)) return;

    layout->SetReadingDirection(c.rtl ? DWRITE_READING_DIRECTION_RIGHT_TO_LEFT
                                      : DWRITE_READING_DIRECTION_LEFT_TO_RIGHT);

    DWRITE_TEXT_ALIGNMENT align = DWRITE_TEXT_ALIGNMENT_LEADING;
    if (c.align == Align::Center) align = DWRITE_TEXT_ALIGNMENT_CENTER;
    else if (c.align == Align::End) align = DWRITE_TEXT_ALIGNMENT_TRAILING;
    layout->SetTextAlignment(align);

    DWRITE_PARAGRAPH_ALIGNMENT valign = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
    if (c.valign == VAlign::Top) valign = DWRITE_PARAGRAPH_ALIGNMENT_NEAR;
    else if (c.valign == VAlign::Bottom) valign = DWRITE_PARAGRAPH_ALIGNMENT_FAR;
    layout->SetParagraphAlignment(valign);

    layout->SetWordWrapping(c.max_lines == 1 ? DWRITE_WORD_WRAPPING_NO_WRAP
                                             : DWRITE_WORD_WRAPPING_WRAP);

    if (c.ellipsis) {
        ComPtr<IDWriteInlineObject> trim_sign;
        if (SUCCEEDED(dwrite_->CreateEllipsisTrimmingSign(fmt, &trim_sign))) {
            DWRITE_TRIMMING trimming{};
            trimming.granularity = DWRITE_TRIMMING_GRANULARITY_CHARACTER;
            layout->SetTrimming(&trimming, trim_sign.Get());
        }
    }

    solid_brush_->SetColor(toColor(c.color));
    d2d_ctx_->DrawTextLayout(D2D1::Point2F(c.rect.x, c.rect.y), layout.Get(), solid_brush_.Get(),
                             D2D1_DRAW_TEXT_OPTIONS_CLIP);
}

void D2DPainter::drawIcon(const Command &c) {
    ID2D1PathGeometry *geo = iconGeometry(c.icon);
    if (!geo) return;

    D2D1_MATRIX_3X2_F saved;
    d2d_ctx_->GetTransform(&saved);

    const float sx = c.rect.w / 24.0f;
    const float sy = c.rect.h / 24.0f;
    D2D1::Matrix3x2F local = D2D1::Matrix3x2F::Scale(sx, sy);
    if (c.flip_rtl) {
        local = D2D1::Matrix3x2F::Translation(-24.0f, 0.0f) * D2D1::Matrix3x2F::Scale(-sx, sy);
    }
    local = local * D2D1::Matrix3x2F::Translation(c.rect.x, c.rect.y);

    d2d_ctx_->SetTransform(local * saved);
    solid_brush_->SetColor(toColor(c.color));
    d2d_ctx_->FillGeometry(geo, solid_brush_.Get());
    d2d_ctx_->SetTransform(saved);
}

void D2DPainter::drawTicket(const Frame &frame, const Command &c) {
    ComPtr<ID2D1PathGeometry> geo;
    if (SUCCEEDED(buildTicketGeometry(d2d_factory_.Get(), c.rect, &geo))) {
        solid_brush_->SetColor(toColor(c.color));
        d2d_ctx_->FillGeometry(geo.Get(), solid_brush_.Get());
    }
    Command label_cmd = c;
    label_cmd.kind = Kind::Text;
    label_cmd.color = c.secondary_color;
    label_cmd.weight = Weight::ExtraBold;
    label_cmd.align = Align::Center;
    label_cmd.valign = VAlign::Center;
    label_cmd.max_lines = 1;
    label_cmd.ellipsis = false;
    drawText(frame, label_cmd);
}

D2D1_COLOR_F D2DPainter::toColor(std::uint32_t argb) {
    const float a = static_cast<float>((argb >> 24) & 0xFFu) / 255.0f;
    const float r = static_cast<float>((argb >> 16) & 0xFFu) / 255.0f;
    const float g = static_cast<float>((argb >> 8) & 0xFFu) / 255.0f;
    const float b = static_cast<float>(argb & 0xFFu) / 255.0f;
    return D2D1::ColorF(r, g, b, a);
}

D2D1_RECT_F D2DPainter::toRect(Rect r) { return D2D1::RectF(r.x, r.y, r.right(), r.bottom()); }

DWRITE_FONT_WEIGHT D2DPainter::toWeight(Weight w) {
    switch (w) {
    case Weight::Normal:
        return DWRITE_FONT_WEIGHT_REGULAR;
    case Weight::Medium:
        return DWRITE_FONT_WEIGHT_MEDIUM;
    case Weight::Bold:
        return DWRITE_FONT_WEIGHT_BOLD;
    case Weight::ExtraBold:
        return DWRITE_FONT_WEIGHT_EXTRA_BOLD;
    }
    return DWRITE_FONT_WEIGHT_REGULAR;
}

} // namespace streams::xbox
