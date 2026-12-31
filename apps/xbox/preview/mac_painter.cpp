#include "mac_painter.h"

#include "brand_shape.h"

#include <CoreFoundation/CoreFoundation.h>
#include <CoreGraphics/CoreGraphics.h>
#include <CoreText/CoreText.h>
#include <ImageIO/ImageIO.h>

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdlib>
#include <filesystem>
#include <vector>

namespace streams::preview {

namespace {

using namespace streams::scene;

constexpr double kPi = 3.14159265358979323846;

void setColorComponents(std::uint32_t argb, CGFloat (&rgba)[4]) {
    rgba[0] = static_cast<CGFloat>((argb >> 16) & 0xFFu) / 255.0;
    rgba[1] = static_cast<CGFloat>((argb >> 8) & 0xFFu) / 255.0;
    rgba[2] = static_cast<CGFloat>(argb & 0xFFu) / 255.0;
    rgba[3] = static_cast<CGFloat>((argb >> 24) & 0xFFu) / 255.0;
}

CGColorRef makeColor(CGColorSpaceRef cs, std::uint32_t argb) {
    CGFloat rgba[4];
    setColorComponents(argb, rgba);
    return CGColorCreate(cs, rgba);
}

CGPathRef createRoundedRectPath(CGRect r, CGFloat radius) {
    if (r.size.width <= 0 || r.size.height <= 0) return nullptr;
    CGFloat max_r = std::min(r.size.width, r.size.height) * 0.5;
    CGFloat cr = std::clamp(radius, 0.0, max_r);
    if (cr <= 0.5) {
        return CGPathCreateWithRect(r, nullptr);
    }
    return CGPathCreateWithRoundedRect(r, cr, cr, nullptr);
}

// Converts an SVG elliptical arc command to cubic Bezier segments per SVG 1.1 Appendix F.6.5.
void addSvgArc(CGMutablePathRef path, double x1, double y1, double rx, double ry, double angle_deg,
               bool large_arc, bool sweep, double x2, double y2) {
    if (std::fabs(x1 - x2) < 1e-6 && std::fabs(y1 - y2) < 1e-6) return;
    rx = std::fabs(rx);
    ry = std::fabs(ry);
    if (rx < 1e-6 || ry < 1e-6) {
        CGPathAddLineToPoint(path, nullptr, x2, y2);
        return;
    }

    double phi = angle_deg * kPi / 180.0;
    double cos_p = std::cos(phi);
    double sin_p = std::sin(phi);

    double dx2 = (x1 - x2) * 0.5;
    double dy2 = (y1 - y2) * 0.5;
    double x1p = cos_p * dx2 + sin_p * dy2;
    double y1p = -sin_p * dx2 + cos_p * dy2;

    double rx_sq = rx * rx;
    double ry_sq = ry * ry;
    double x1p_sq = x1p * x1p;
    double y1p_sq = y1p * y1p;

    double radii_check = x1p_sq / rx_sq + y1p_sq / ry_sq;
    if (radii_check > 1.0) {
        double s = std::sqrt(radii_check);
        rx *= s;
        ry *= s;
        rx_sq = rx * rx;
        ry_sq = ry * ry;
    }

    double sign = (large_arc == sweep) ? -1.0 : 1.0;
    double num = std::max(0.0, rx_sq * ry_sq - rx_sq * y1p_sq - ry_sq * x1p_sq);
    double den = rx_sq * y1p_sq + ry_sq * x1p_sq;
    double coef = (den > 1e-12) ? (sign * std::sqrt(num / den)) : 0.0;
    double cxp = coef * (rx * y1p / ry);
    double cyp = coef * (-ry * x1p / rx);

    double cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5;
    double cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5;

    auto vecAngle = [](double ux, double uy, double vx, double vy) {
        double dot = ux * vx + uy * vy;
        double len = std::sqrt((ux * ux + uy * uy) * (vx * vx + vy * vy));
        double c = (len > 1e-12) ? std::clamp(dot / len, -1.0, 1.0) : 1.0;
        double a = std::acos(c);
        return (ux * vy - uy * vx < 0.0) ? -a : a;
    };

    double ux = (x1p - cxp) / rx;
    double uy = (y1p - cyp) / ry;
    double vx = (-x1p - cxp) / rx;
    double vy = (-y1p - cyp) / ry;

    double theta1 = vecAngle(1.0, 0.0, ux, uy);
    double dtheta = vecAngle(ux, uy, vx, vy);
    if (!sweep && dtheta > 0.0) dtheta -= 2.0 * kPi;
    else if (sweep && dtheta < 0.0) dtheta += 2.0 * kPi;

    int segments = std::max(1, static_cast<int>(std::ceil(std::fabs(dtheta) / (kPi * 0.5))));
    double delta = dtheta / segments;
    double alpha = (4.0 / 3.0) * std::tan(delta * 0.25);

    for (int i = 0; i < segments; ++i) {
        double t1 = theta1 + i * delta;
        double t2 = t1 + delta;
        double c1 = std::cos(t1), s1 = std::sin(t1);
        double c2 = std::cos(t2), s2 = std::sin(t2);

        double p1x = c1 - alpha * s1;
        double p1y = s1 + alpha * c1;
        double p2x = c2 + alpha * s2;
        double p2y = s2 - alpha * c2;

        auto mapPt = [&](double px, double py, double &ox, double &oy) {
            ox = cx + cos_p * (rx * px) - sin_p * (ry * py);
            oy = cy + sin_p * (rx * px) + cos_p * (ry * py);
        };

        double cp1x, cp1y, cp2x, cp2y, ex, ey;
        mapPt(p1x, p1y, cp1x, cp1y);
        mapPt(p2x, p2y, cp2x, cp2y);
        mapPt(c2, s2, ex, ey);
        CGPathAddCurveToPoint(path, nullptr, cp1x, cp1y, cp2x, cp2y, ex, ey);
    }
}

CGPathRef parseSvgPath(const char *d) {
    CGMutablePathRef path = CGPathCreateMutable();
    const char *p = d;

    auto skipWs = [&]() {
        while (*p && (std::isspace(static_cast<unsigned char>(*p)) || *p == ',')) ++p;
    };
    auto hasNumber = [&]() {
        skipWs();
        return *p == '+' || *p == '-' || *p == '.' || std::isdigit(static_cast<unsigned char>(*p));
    };
    auto readNum = [&]() -> double {
        skipWs();
        char *end = nullptr;
        double v = std::strtod(p, &end);
        if (end == p) return 0.0;
        p = end;
        return v;
    };
    auto readFlag = [&]() -> bool {
        skipWs();
        if (*p == '0' || *p == '1') {
            bool v = (*p == '1');
            ++p;
            return v;
        }
        return readNum() != 0.0;
    };

    double cx = 0.0, cy = 0.0;
    double sx = 0.0, sy = 0.0;
    double last_cpx = 0.0, last_cpy = 0.0;
    char last_cmd = 0;
    char cmd = 0;

    while (*p) {
        skipWs();
        if (!*p) break;
        if (std::isalpha(static_cast<unsigned char>(*p))) {
            cmd = *p++;
        }
        switch (cmd) {
        case 'M':
        case 'm': {
            bool first = true;
            while (hasNumber()) {
                double x = readNum();
                double y = readNum();
                if (cmd == 'm') {
                    x += cx;
                    y += cy;
                }
                if (first) {
                    CGPathMoveToPoint(path, nullptr, x, y);
                    sx = x;
                    sy = y;
                    first = false;
                } else {
                    CGPathAddLineToPoint(path, nullptr, x, y);
                }
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            cmd = (cmd == 'M') ? 'L' : 'l';
            break;
        }
        case 'L':
        case 'l': {
            while (hasNumber()) {
                double x = readNum();
                double y = readNum();
                if (cmd == 'l') {
                    x += cx;
                    y += cy;
                }
                CGPathAddLineToPoint(path, nullptr, x, y);
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            break;
        }
        case 'H':
        case 'h': {
            while (hasNumber()) {
                double x = readNum();
                if (cmd == 'h') x += cx;
                CGPathAddLineToPoint(path, nullptr, x, cy);
                cx = x;
                last_cmd = cmd;
            }
            break;
        }
        case 'V':
        case 'v': {
            while (hasNumber()) {
                double y = readNum();
                if (cmd == 'v') y += cy;
                CGPathAddLineToPoint(path, nullptr, cx, y);
                cy = y;
                last_cmd = cmd;
            }
            break;
        }
        case 'C':
        case 'c': {
            while (hasNumber()) {
                double x1 = readNum(), y1 = readNum();
                double x2 = readNum(), y2 = readNum();
                double x = readNum(), y = readNum();
                if (cmd == 'c') {
                    x1 += cx; y1 += cy;
                    x2 += cx; y2 += cy;
                    x += cx;  y += cy;
                }
                CGPathAddCurveToPoint(path, nullptr, x1, y1, x2, y2, x, y);
                last_cpx = x2;
                last_cpy = y2;
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            break;
        }
        case 'S':
        case 's': {
            while (hasNumber()) {
                double x1 = cx, y1 = cy;
                if (last_cmd == 'C' || last_cmd == 'c' || last_cmd == 'S' || last_cmd == 's') {
                    x1 = 2.0 * cx - last_cpx;
                    y1 = 2.0 * cy - last_cpy;
                }
                double x2 = readNum(), y2 = readNum();
                double x = readNum(), y = readNum();
                if (cmd == 's') {
                    x2 += cx; y2 += cy;
                    x += cx;  y += cy;
                }
                CGPathAddCurveToPoint(path, nullptr, x1, y1, x2, y2, x, y);
                last_cpx = x2;
                last_cpy = y2;
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            break;
        }
        case 'Q':
        case 'q': {
            while (hasNumber()) {
                double x1 = readNum(), y1 = readNum();
                double x = readNum(), y = readNum();
                if (cmd == 'q') {
                    x1 += cx; y1 += cy;
                    x += cx;  y += cy;
                }
                CGPathAddQuadCurveToPoint(path, nullptr, x1, y1, x, y);
                last_cpx = x1;
                last_cpy = y1;
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            break;
        }
        case 'A':
        case 'a': {
            while (hasNumber()) {
                double rx = readNum(), ry = readNum(), rot = readNum();
                bool la = readFlag(), sw = readFlag();
                double x = readNum(), y = readNum();
                if (cmd == 'a') {
                    x += cx;
                    y += cy;
                }
                addSvgArc(path, cx, cy, rx, ry, rot, la, sw, x, y);
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            break;
        }
        case 'Z':
        case 'z': {
            CGPathCloseSubpath(path);
            cx = sx;
            cy = sy;
            last_cmd = cmd;
            break;
        }
        default:
            if (*p) ++p;
            break;
        }
    }
    return path;
}

CTFontDescriptorRef bundledInterDescriptor() {
    static CTFontDescriptorRef cached = []() -> CTFontDescriptorRef {
        const char *candidates[] = {
            "apps/xbox/assets/inter.ttf",
            "assets/inter.ttf",
            "../assets/inter.ttf",
        };
        for (const char *rel : candidates) {
            std::error_code ec;
            if (!std::filesystem::is_regular_file(rel, ec)) continue;
            std::string abs = std::filesystem::absolute(rel, ec).string();
            if (ec || abs.empty()) continue;
            CFStringRef cf_path = CFStringCreateWithCString(kCFAllocatorDefault, abs.c_str(),
                                                            kCFStringEncodingUTF8);
            if (!cf_path) continue;
            CFURLRef url = CFURLCreateWithFileSystemPath(kCFAllocatorDefault, cf_path,
                                                         kCFURLPOSIXPathStyle, false);
            CFRelease(cf_path);
            if (!url) continue;
            CFArrayRef descs = CTFontManagerCreateFontDescriptorsFromURL(url);
            CFRelease(url);
            if (!descs) continue;
            CTFontDescriptorRef found = nullptr;
            if (CFArrayGetCount(descs) > 0) {
                found = static_cast<CTFontDescriptorRef>(
                    CFRetain(CFArrayGetValueAtIndex(descs, 0)));
            }
            CFRelease(descs);
            if (found) return found;
        }
        return nullptr;
    }();
    return cached;
}

CTFontRef makeFont(float size, Weight weight) {
    if (CTFontDescriptorRef base = bundledInterDescriptor()) {
        // Variable TrueType 'wght' axis tag: ('w'<<24)|('g'<<16)|('h'<<8)|'t' = 0x77676874.
        const std::int32_t wght_tag = 0x77676874;
        double wght_val = 400.0;
        switch (weight) {
        case Weight::Normal: wght_val = 400.0; break;
        case Weight::Medium: wght_val = 500.0; break;
        case Weight::Bold: wght_val = 700.0; break;
        case Weight::ExtraBold: wght_val = 800.0; break;
        }
        CFNumberRef axis_key =
            CFNumberCreate(kCFAllocatorDefault, kCFNumberSInt32Type, &wght_tag);
        CFNumberRef axis_val =
            CFNumberCreate(kCFAllocatorDefault, kCFNumberDoubleType, &wght_val);
        const void *var_k[1] = {axis_key};
        const void *var_v[1] = {axis_val};
        CFDictionaryRef variation = CFDictionaryCreate(
            kCFAllocatorDefault, var_k, var_v, 1, &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks);
        const void *attr_k[1] = {kCTFontVariationAttribute};
        const void *attr_v[1] = {variation};
        CFDictionaryRef attrs = CFDictionaryCreate(
            kCFAllocatorDefault, attr_k, attr_v, 1, &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks);
        CTFontDescriptorRef varied = CTFontDescriptorCreateCopyWithAttributes(base, attrs);
        CTFontRef font = CTFontCreateWithFontDescriptor(varied, static_cast<CGFloat>(size), nullptr);
        CFRelease(varied);
        CFRelease(attrs);
        CFRelease(variation);
        CFRelease(axis_val);
        CFRelease(axis_key);
        if (font) return font;
    }

    CFStringRef name = CFSTR("HelveticaNeue");
    switch (weight) {
    case Weight::Normal: name = CFSTR("HelveticaNeue"); break;
    case Weight::Medium: name = CFSTR("HelveticaNeue-Medium"); break;
    case Weight::Bold: name = CFSTR("HelveticaNeue-Bold"); break;
    case Weight::ExtraBold: name = CFSTR("HelveticaNeue-Bold"); break;
    }
    CTFontRef font = CTFontCreateWithName(name, static_cast<CGFloat>(size), nullptr);
    if (!font) {
        font = CTFontCreateWithName(CFSTR("Helvetica"), static_cast<CGFloat>(size), nullptr);
    }
    return font;
}

void drawTextCommand(CGContextRef ctx, CGColorSpaceRef cs, const Command &cmd,
                     std::string_view utf8) {
    if (utf8.empty() || cmd.rect.empty()) return;

    CFStringRef str = CFStringCreateWithBytes(
        kCFAllocatorDefault, reinterpret_cast<const UInt8 *>(utf8.data()),
        static_cast<CFIndex>(utf8.size()), kCFStringEncodingUTF8, false);
    if (!str) return;

    CTFontRef font = makeFont(cmd.font_size, cmd.weight);
    CGColorRef color = makeColor(cs, cmd.color);

    CTTextAlignment ct_align = kCTTextAlignmentLeft;
    if (cmd.align == Align::Center) {
        ct_align = kCTTextAlignmentCenter;
    } else if (cmd.align == Align::End) {
        ct_align = cmd.rtl ? kCTTextAlignmentLeft : kCTTextAlignmentRight;
    } else {
        ct_align = cmd.rtl ? kCTTextAlignmentRight : kCTTextAlignmentLeft;
    }

    CTWritingDirection dir =
        cmd.rtl ? kCTWritingDirectionRightToLeft : kCTWritingDirectionLeftToRight;
    CGFloat line_spacing = std::max<CGFloat>(2.0, cmd.font_size * 0.22);

    CTParagraphStyleSetting settings[3] = {
        {kCTParagraphStyleSpecifierAlignment, sizeof(ct_align), &ct_align},
        {kCTParagraphStyleSpecifierBaseWritingDirection, sizeof(dir), &dir},
        {kCTParagraphStyleSpecifierLineSpacingAdjustment, sizeof(line_spacing), &line_spacing},
    };
    CTParagraphStyleRef pstyle = CTParagraphStyleCreate(settings, 3);

    const void *keys[3] = {kCTFontAttributeName, kCTForegroundColorAttributeName,
                           kCTParagraphStyleAttributeName};
    const void *vals[3] = {font, color, pstyle};
    CFDictionaryRef attrs = CFDictionaryCreate(
        kCFAllocatorDefault, keys, vals, 3, &kCFTypeDictionaryKeyCallBacks,
        &kCFTypeDictionaryValueCallBacks);
    CFAttributedStringRef attr_str = CFAttributedStringCreate(kCFAllocatorDefault, str, attrs);

    CTTypesetterRef typesetter = CTTypesetterCreateWithAttributedString(attr_str);
    CFIndex total_len = CFStringGetLength(str);
    int max_lines = std::max(1, cmd.max_lines);
    double max_w = std::max<double>(1.0, cmd.rect.w);

    std::vector<CTLineRef> lines;
    lines.reserve(static_cast<std::size_t>(max_lines));
    CFIndex pos = 0;
    for (int l = 0; l < max_lines && pos < total_len; ++l) {
        bool last_line = (l == max_lines - 1);
        CFIndex count = last_line ? (total_len - pos)
                                  : CTTypesetterSuggestLineBreak(typesetter, pos, max_w);
        if (count <= 0) break;
        CTLineRef line = CTTypesetterCreateLine(typesetter, CFRangeMake(pos, count));
        if (last_line && cmd.ellipsis) {
            double line_w = CTLineGetTypographicBounds(line, nullptr, nullptr, nullptr);
            if (line_w > max_w + 0.5) {
                CFAttributedStringRef ell_str =
                    CFAttributedStringCreate(kCFAllocatorDefault, CFSTR("…"), attrs);
                CTLineRef ell_token = CTLineCreateWithAttributedString(ell_str);
                CTLineRef trunc =
                    CTLineCreateTruncatedLine(line, max_w, kCTLineTruncationEnd, ell_token);
                CFRelease(ell_token);
                CFRelease(ell_str);
                if (trunc) {
                    CFRelease(line);
                    line = trunc;
                }
            }
        }
        lines.push_back(line);
        pos += count;
    }

    CGFloat ascent = CTFontGetAscent(font);
    CGFloat descent = CTFontGetDescent(font);
    CGFloat leading = std::max<CGFloat>(line_spacing, CTFontGetLeading(font));
    CGFloat single_h = ascent + descent;
    CGFloat step_h = single_h + leading;
    CGFloat block_h = lines.empty() ? 0.0 : (single_h + step_h * (static_cast<CGFloat>(lines.size()) - 1.0));

    CGFloat top_y = cmd.rect.y;
    if (cmd.valign == VAlign::Center) {
        top_y = cmd.rect.y + (cmd.rect.h - block_h) * 0.5;
    } else if (cmd.valign == VAlign::Bottom) {
        top_y = cmd.rect.bottom() - block_h;
    }

    CGContextSaveGState(ctx);
    CGContextClipToRect(ctx, CGRectMake(cmd.rect.x - 2.0, cmd.rect.y - 2.0, cmd.rect.w + 4.0,
                                        cmd.rect.h + 4.0));
    CGContextSetTextMatrix(ctx, CGAffineTransformMakeScale(1.0, -1.0));

    for (std::size_t i = 0; i < lines.size(); ++i) {
        CTLineRef line = lines[i];
        double line_w = CTLineGetTypographicBounds(line, nullptr, nullptr, nullptr);
        double pen_x = cmd.rect.x;
        if (ct_align == kCTTextAlignmentCenter) {
            pen_x = cmd.rect.x + (cmd.rect.w - line_w) * 0.5;
        } else if (ct_align == kCTTextAlignmentRight) {
            pen_x = cmd.rect.right() - line_w;
        }
        double baseline_y = top_y + ascent + static_cast<double>(i) * step_h;
        CGContextSetTextPosition(ctx, pen_x, baseline_y);
        CTLineDraw(line, ctx);
        CFRelease(line);
    }

    CGContextRestoreGState(ctx);
    CFRelease(typesetter);
    CFRelease(attr_str);
    CFRelease(attrs);
    CFRelease(pstyle);
    CFRelease(color);
    CFRelease(font);
    CFRelease(str);
}

CGImageRef loadImageFromBytes(const std::string &bytes) {
    if (bytes.empty()) return nullptr;
    CFDataRef data = CFDataCreateWithBytesNoCopy(
        kCFAllocatorDefault, reinterpret_cast<const UInt8 *>(bytes.data()),
        static_cast<CFIndex>(bytes.size()), kCFAllocatorNull);
    if (!data) return nullptr;
    CGImageSourceRef src = CGImageSourceCreateWithData(data, nullptr);
    CFRelease(data);
    if (!src) return nullptr;
    CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, nullptr);
    CFRelease(src);
    return img;
}

CGImageRef loadLocalImage(const std::string &path) {
    if (path.empty() || !std::filesystem::exists(path)) return nullptr;
    CFStringRef cf_path = CFStringCreateWithCString(kCFAllocatorDefault, path.c_str(),
                                                    kCFStringEncodingUTF8);
    if (!cf_path) return nullptr;
    CFURLRef url = CFURLCreateWithFileSystemPath(kCFAllocatorDefault, cf_path,
                                                 kCFURLPOSIXPathStyle, false);
    CFRelease(cf_path);
    if (!url) return nullptr;
    CGImageSourceRef src = CGImageSourceCreateWithURL(url, nullptr);
    CFRelease(url);
    if (!src) return nullptr;
    CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, nullptr);
    CFRelease(src);
    return img;
}

void drawBrandMark(CGContextRef ctx, CGColorSpaceRef cs, CGRect r) {
    namespace bm = streams::paint::brand_mark;
    if constexpr (bm::kLayerCount == 0) {
        (void)ctx;
        (void)cs;
        (void)r;
        return;
    } else {
    static const std::vector<CGPathRef> paths = []() {
        std::vector<CGPathRef> out;
        out.reserve(bm::kLayerCount);
        for (std::size_t i = 0; i < bm::kLayerCount; ++i) {
            out.push_back(parseSvgPath(bm::kLayers[i].path));
        }
        return out;
    }();

    const double sx = r.size.width / std::max<double>(1.0, bm::viewbox_w);
    const double sy = r.size.height / std::max<double>(1.0, bm::viewbox_h);
    const double scale = std::min(sx, sy);
    const double dx = r.origin.x + (r.size.width - bm::viewbox_w * scale) * 0.5;
    const double dy = r.origin.y + (r.size.height - bm::viewbox_h * scale) * 0.5;

    CGContextSaveGState(ctx);
    CGContextTranslateCTM(ctx, dx, dy);
    CGContextScaleCTM(ctx, scale, scale);

    for (std::size_t i = 0; i < bm::kLayerCount; ++i) {
        const auto &layer = bm::kLayers[i];
        CGPathRef p = paths[i];
        if (!p || layer.stop_count < 2) continue;

        CGContextSaveGState(ctx);
        CGContextAddPath(ctx, p);
        CGContextClip(ctx);

        std::vector<CGColorRef> c_refs;
        std::vector<const void *> ptrs;
        std::vector<CGFloat> locs;
        c_refs.reserve(layer.stop_count);
        ptrs.reserve(layer.stop_count);
        locs.reserve(layer.stop_count);
        for (std::size_t s = 0; s < layer.stop_count; ++s) {
            CGColorRef cr = makeColor(cs, layer.stops[s].color);
            c_refs.push_back(cr);
            ptrs.push_back(cr);
            locs.push_back(static_cast<CGFloat>(layer.stops[s].offset));
        }
        CFArrayRef colors = CFArrayCreate(kCFAllocatorDefault, ptrs.data(),
                                          static_cast<CFIndex>(ptrs.size()),
                                          &kCFTypeArrayCallBacks);
        CGGradientRef grad = CGGradientCreateWithColors(cs, colors, locs.data());
        CGContextDrawLinearGradient(ctx, grad, CGPointMake(layer.x1, layer.y1),
                                    CGPointMake(layer.x2, layer.y2),
                                    kCGGradientDrawsBeforeStartLocation |
                                        kCGGradientDrawsAfterEndLocation);
        CGGradientRelease(grad);
        CFRelease(colors);
        for (CGColorRef cr : c_refs) CGColorRelease(cr);
        CGContextRestoreGState(ctx);
    }

    CGContextRestoreGState(ctx);
    }
}

void drawTicket(CGContextRef ctx, CGColorSpaceRef cs, const Command &cmd, std::string_view label) {
    CGRect r = CGRectMake(cmd.rect.x, cmd.rect.y, cmd.rect.w, cmd.rect.h);
    CGFloat rim = 1.0;
    CGFloat left = r.origin.x + rim;
    CGFloat top = r.origin.y + rim;
    CGFloat right = r.origin.x + r.size.width - rim;
    CGFloat bottom = r.origin.y + r.size.height - rim;
    CGFloat mid = (top + bottom) * 0.5;
    CGFloat corner = cmd.radius;
    CGFloat notch = cmd.font_size >= 12.0f ? cmd.font_size * 0.28f : 0.0f;

    CGMutablePathRef path = CGPathCreateMutable();
    CGPathMoveToPoint(path, nullptr, left + corner, top);
    CGPathAddLineToPoint(path, nullptr, right - corner, top);
    CGPathAddArcToPoint(path, nullptr, right, top, right, top + corner, corner);
    if (notch > 0.0) {
        CGPathAddLineToPoint(path, nullptr, right, mid - notch);
        CGPathAddArc(path, nullptr, right, mid, notch, -kPi * 0.5, kPi * 0.5, true);
    }
    CGPathAddLineToPoint(path, nullptr, right, bottom - corner);
    CGPathAddArcToPoint(path, nullptr, right, bottom, right - corner, bottom, corner);
    CGPathAddLineToPoint(path, nullptr, left + corner, bottom);
    CGPathAddArcToPoint(path, nullptr, left, bottom, left, bottom - corner, corner);
    if (notch > 0.0) {
        CGPathAddLineToPoint(path, nullptr, left, mid + notch);
        CGPathAddArc(path, nullptr, left, mid, notch, kPi * 0.5, -kPi * 0.5, true);
    }
    CGPathAddLineToPoint(path, nullptr, left, top + corner);
    CGPathAddArcToPoint(path, nullptr, left, top, left + corner, top, corner);
    CGPathCloseSubpath(path);

    CGColorRef rim_c = makeColor(cs, 0x8C000000u);
    CGColorRef fill_c = makeColor(cs, cmd.color);
    CGContextSaveGState(ctx);
    CGContextAddPath(ctx, path);
    CGContextSetStrokeColorWithColor(ctx, rim_c);
    CGContextSetLineWidth(ctx, rim * 2.0);
    CGContextStrokePath(ctx);

    CGContextAddPath(ctx, path);
    CGContextSetFillColorWithColor(ctx, fill_c);
    CGContextFillPath(ctx);
    CGContextRestoreGState(ctx);

    CGColorRelease(rim_c);
    CGColorRelease(fill_c);
    CGPathRelease(path);

    Command text_cmd{};
    text_cmd.kind = Kind::Text;
    text_cmd.rect = cmd.rect;
    text_cmd.font_size = cmd.font_size;
    text_cmd.weight = Weight::ExtraBold;
    text_cmd.color = cmd.secondary_color;
    text_cmd.max_lines = 1;
    text_cmd.align = Align::Center;
    text_cmd.valign = VAlign::Center;
    text_cmd.ellipsis = false;
    text_cmd.rtl = false;
    drawTextCommand(ctx, cs, text_cmd, label);
}

bool writeCgImageToPng(CGImageRef image, const std::string &out_png_path) {
    CFStringRef cf_path = CFStringCreateWithCString(kCFAllocatorDefault, out_png_path.c_str(),
                                                    kCFStringEncodingUTF8);
    if (!cf_path) return false;
    CFURLRef url = CFURLCreateWithFileSystemPath(kCFAllocatorDefault, cf_path,
                                                 kCFURLPOSIXPathStyle, false);
    CFRelease(cf_path);
    if (!url) return false;

    CGImageDestinationRef dest = CGImageDestinationCreateWithURL(url, CFSTR("public.png"), 1, nullptr);
    CFRelease(url);
    if (!dest) return false;
    CGImageDestinationAddImage(dest, image, nullptr);
    bool ok = CGImageDestinationFinalize(dest);
    CFRelease(dest);
    return ok;
}

} // namespace

bool renderPngImpl(const Frame &frame, const std::string &out_png_path, const ImageCache *images,
                   const std::string &asset_root) {
    constexpr int W = streams::paint::Ref::W;
    constexpr int H = streams::paint::Ref::H;

    CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(nullptr, W, H, 8, W * 4, cs,
                                             kCGImageAlphaPremultipliedLast);
    if (!ctx) {
        CGColorSpaceRelease(cs);
        return false;
    }

    // Top-left coordinate system matching 1920x1080 reference pixels.
    CGContextTranslateCTM(ctx, 0.0, static_cast<CGFloat>(H));
    CGContextScaleCTM(ctx, 1.0, -1.0);
    CGContextSetAllowsAntialiasing(ctx, true);
    CGContextSetShouldAntialias(ctx, true);
    CGContextSetAllowsFontSmoothing(ctx, true);
    CGContextSetShouldSmoothFonts(ctx, true);

    const auto &stops = frame.stops();
    for (const auto &cmd : frame.commands()) {
        CGRect r = CGRectMake(cmd.rect.x, cmd.rect.y, cmd.rect.w, cmd.rect.h);
        switch (cmd.kind) {
        case Kind::FillRect: {
            CGPathRef path = createRoundedRectPath(r, cmd.radius);
            if (!path) break;
            CGColorRef color = makeColor(cs, cmd.color);
            CGContextSaveGState(ctx);
            CGContextAddPath(ctx, path);
            CGContextSetFillColorWithColor(ctx, color);
            CGContextFillPath(ctx);
            CGContextRestoreGState(ctx);
            CGColorRelease(color);
            CGPathRelease(path);
            break;
        }
        case Kind::StrokeRect: {
            CGFloat half = cmd.stroke_width * 0.5;
            CGRect inset = CGRectInset(r, half, half);
            CGPathRef path = createRoundedRectPath(inset, std::max<CGFloat>(0.0, cmd.radius - half));
            if (!path) break;
            CGColorRef color = makeColor(cs, cmd.color);
            CGContextSaveGState(ctx);
            CGContextAddPath(ctx, path);
            CGContextSetStrokeColorWithColor(ctx, color);
            CGContextSetLineWidth(ctx, cmd.stroke_width);
            CGContextStrokePath(ctx);
            CGContextRestoreGState(ctx);
            CGColorRelease(color);
            CGPathRelease(path);
            break;
        }
        case Kind::LinearGradient: {
            if (cmd.stop_count == 0 || cmd.stop_offset + cmd.stop_count > stops.size()) break;
            CGPathRef path = createRoundedRectPath(r, cmd.radius);
            if (!path) break;

            std::vector<CGColorRef> c_refs;
            std::vector<const void *> c_ptrs;
            std::vector<CGFloat> locs;
            c_refs.reserve(cmd.stop_count);
            c_ptrs.reserve(cmd.stop_count);
            locs.reserve(cmd.stop_count);
            for (std::uint32_t i = 0; i < cmd.stop_count; ++i) {
                const auto &s = stops[cmd.stop_offset + i];
                CGColorRef cr = makeColor(cs, s.color);
                c_refs.push_back(cr);
                c_ptrs.push_back(cr);
                locs.push_back(s.offset);
            }
            CFArrayRef colors = CFArrayCreate(
                kCFAllocatorDefault, c_ptrs.data(), static_cast<CFIndex>(c_ptrs.size()),
                &kCFTypeArrayCallBacks);
            CGGradientRef grad = CGGradientCreateWithColors(cs, colors, locs.data());

            CGContextSaveGState(ctx);
            CGContextAddPath(ctx, path);
            CGContextClip(ctx);
            CGPoint p0 = CGPointMake(cmd.rect.x + cmd.x0 * cmd.rect.w,
                                     cmd.rect.y + cmd.y0 * cmd.rect.h);
            CGPoint p1 = CGPointMake(cmd.rect.x + cmd.x1 * cmd.rect.w,
                                     cmd.rect.y + cmd.y1 * cmd.rect.h);
            CGContextDrawLinearGradient(ctx, grad, p0, p1,
                                        kCGGradientDrawsBeforeStartLocation |
                                            kCGGradientDrawsAfterEndLocation);
            CGContextRestoreGState(ctx);

            CGGradientRelease(grad);
            CFRelease(colors);
            for (CGColorRef cr : c_refs) CGColorRelease(cr);
            CGPathRelease(path);
            break;
        }
        case Kind::Picture: {
            CGPathRef path = createRoundedRectPath(r, cmd.radius);
            if (!path) break;
            CGContextSaveGState(ctx);
            CGContextAddPath(ctx, path);
            CGContextClip(ctx);
            if (cmd.opacity < 0.999f) {
                CGContextSetAlpha(ctx, cmd.opacity);
            }
            std::string_view url = frame.view(cmd.span);
            CGImageRef img = nullptr;
            if (!url.empty() && images != nullptr) {
                auto it = images->find(std::string(url));
                if (it != images->end()) {
                    img = loadImageFromBytes(it->second);
                }
            }
            if (!img) {
                std::string resolved;
                if (!url.empty()) {
                    if (url.starts_with("file://")) {
                        resolved = std::string(url.substr(7));
                    } else if (url.starts_with("/")) {
                        resolved = std::string(url);
                    } else if (!asset_root.empty()) {
                        resolved = asset_root + "/" + std::string(url);
                    }
                }
                img = loadLocalImage(resolved);
            }
            if (img) {
                double iw = static_cast<double>(CGImageGetWidth(img));
                double ih = static_cast<double>(CGImageGetHeight(img));
                double sx = r.size.width / std::max(1.0, iw);
                double sy = r.size.height / std::max(1.0, ih);
                double scale = (cmd.crop == Crop::Cover) ? std::max(sx, sy) : std::min(sx, sy);
                double dw = iw * scale;
                double dh = ih * scale;
                double dx = r.origin.x + (r.size.width - dw) * 0.5;
                double dy = r.origin.y + (r.size.height - dh) * 0.5;
                // Flip image right-side-up in top-down context.
                CGContextTranslateCTM(ctx, dx, dy + dh);
                CGContextScaleCTM(ctx, 1.0, -1.0);
                CGContextDrawImage(ctx, CGRectMake(0.0, 0.0, dw, dh), img);
                CGImageRelease(img);
            } else if (cmd.role == Role::BrandMark) {
                drawBrandMark(ctx, cs, r);
            } else if ((cmd.secondary_color >> 24) != 0) {
                CGColorRef fb = makeColor(cs, cmd.secondary_color);
                CGContextSetFillColorWithColor(ctx, fb);
                CGContextFillRect(ctx, r);
                CGColorRelease(fb);
            }
            CGContextRestoreGState(ctx);
            CGPathRelease(path);
            break;
        }
        case Kind::Text: {
            drawTextCommand(ctx, cs, cmd, frame.view(cmd.span));
            break;
        }
        case Kind::Icon: {
            const IconSpec &spec = iconSpec(cmd.icon);
            if (spec.path_count <= 0) break;
            CGColorRef color = makeColor(cs, cmd.color);
            CGContextSaveGState(ctx);
            CGContextTranslateCTM(ctx, cmd.rect.x, cmd.rect.y);
            if (cmd.flip_rtl) {
                CGContextTranslateCTM(ctx, cmd.rect.w, 0.0);
                CGContextScaleCTM(ctx, -1.0, 1.0);
            }
            CGContextScaleCTM(ctx, cmd.rect.w / spec.viewport, cmd.rect.h / spec.viewport);
            for (int i = 0; i < spec.path_count; ++i) {
                CGPathRef p = parseSvgPath(spec.paths[i].d);
                CGContextAddPath(ctx, p);
                if (spec.paths[i].fill) {
                    CGContextSetFillColorWithColor(ctx, color);
                    CGContextFillPath(ctx);
                } else {
                    CGContextSetStrokeColorWithColor(ctx, color);
                    CGContextSetLineWidth(ctx, spec.paths[i].stroke_width);
                    CGContextSetLineCap(ctx, kCGLineCapRound);
                    CGContextSetLineJoin(ctx, kCGLineJoinRound);
                    CGContextStrokePath(ctx);
                }
                CGPathRelease(p);
            }
            CGContextRestoreGState(ctx);
            CGColorRelease(color);
            break;
        }
        case Kind::Ticket: {
            drawTicket(ctx, cs, cmd, frame.view(cmd.span));
            break;
        }
        case Kind::PushClip: {
            CGContextSaveGState(ctx);
            CGPathRef path = createRoundedRectPath(r, cmd.radius);
            if (path) {
                CGContextAddPath(ctx, path);
                CGContextClip(ctx);
                CGPathRelease(path);
            }
            break;
        }
        case Kind::PopClip: {
            CGContextRestoreGState(ctx);
            break;
        }
        case Kind::PushOpacity: {
            CGContextSaveGState(ctx);
            CGContextSetAlpha(ctx, cmd.opacity);
            CGContextBeginTransparencyLayer(ctx, nullptr);
            break;
        }
        case Kind::PopOpacity: {
            CGContextEndTransparencyLayer(ctx);
            CGContextRestoreGState(ctx);
            break;
        }
        }
    }

    CGImageRef out_img = CGBitmapContextCreateImage(ctx);
    bool ok = (out_img != nullptr) &&
              (out_png_path.empty() ? true : writeCgImageToPng(out_img, out_png_path));
    if (out_img) CGImageRelease(out_img);
    CGContextRelease(ctx);
    CGColorSpaceRelease(cs);
    return ok;
}

bool renderPng(const Frame &frame, const std::string &out_png_path, const std::string &asset_root) {
    return renderPngImpl(frame, out_png_path, nullptr, asset_root);
}

bool renderPngWithImages(const Frame &frame, const std::string &out_png_path,
                         const ImageCache &images, const std::string &asset_root) {
    return renderPngImpl(frame, out_png_path, &images, asset_root);
}

bool rasteriseFrameWithImages(const Frame &frame, const ImageCache &images,
                              const std::string &asset_root) {
    return renderPngImpl(frame, std::string(), &images, asset_root);
}

bool composeSheet(const std::string &left_png_path, const std::string &right_png_path,
                  const std::string &out_png_path, const std::string &title,
                  const std::string &left_label, const std::string &right_label) {
    constexpr int kTileW = 928;
    constexpr int kTileH = 522;
    constexpr int kPad = 20;
    constexpr int kHeaderH = 74;
    constexpr int kW = kPad * 3 + kTileW * 2; // 1916
    constexpr int kH = kHeaderH + kTileH + kPad; // 616

    CGImageRef left_img = loadLocalImage(left_png_path);
    CGImageRef right_img = loadLocalImage(right_png_path);
    if (!right_img) {
        if (left_img) CGImageRelease(left_img);
        return false;
    }

    CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(nullptr, kW, kH, 8, kW * 4, cs,
                                             kCGImageAlphaPremultipliedLast);
    if (!ctx) {
        if (left_img) CGImageRelease(left_img);
        CGImageRelease(right_img);
        CGColorSpaceRelease(cs);
        return false;
    }

    CGContextTranslateCTM(ctx, 0.0, static_cast<CGFloat>(kH));
    CGContextScaleCTM(ctx, 1.0, -1.0);

    // Sheet background.
    CGColorRef bg = makeColor(cs, 0xFF0D0D0Fu);
    CGContextSetFillColorWithColor(ctx, bg);
    CGContextFillRect(ctx, CGRectMake(0, 0, kW, kH));
    CGColorRelease(bg);

    // Header labels.
    auto drawHeader = [&](Rect rect, std::string_view text, float sz, Weight w, std::uint32_t col,
                          Align align) {
        Command cmd{};
        cmd.kind = Kind::Text;
        cmd.rect = rect;
        cmd.font_size = sz;
        cmd.weight = w;
        cmd.color = col;
        cmd.align = align;
        cmd.valign = VAlign::Center;
        drawTextCommand(ctx, cs, cmd, text);
    };

    drawHeader({static_cast<float>(kPad), 6.0f, static_cast<float>(kW - kPad * 2), 34.0f}, title,
               24.0f, Weight::Bold, 0xFFFFFFFFu, Align::Center);
    drawHeader({static_cast<float>(kPad), 40.0f, static_cast<float>(kTileW), 28.0f}, left_label,
               18.0f, Weight::Medium, 0xFFA3A3A3u, Align::Center);
    drawHeader({static_cast<float>(kPad * 2 + kTileW), 40.0f, static_cast<float>(kTileW), 28.0f},
               right_label, 18.0f, Weight::Medium, 0xFFA3A3A3u, Align::Center);

    auto blitTile = [&](CGImageRef img, int x, int y) {
        if (!img) {
            CGColorRef empty_c = makeColor(cs, 0xFF1C1C20u);
            CGContextSetFillColorWithColor(ctx, empty_c);
            CGContextFillRect(ctx, CGRectMake(x, y, kTileW, kTileH));
            CGColorRelease(empty_c);
            drawHeader({static_cast<float>(x), static_cast<float>(y), static_cast<float>(kTileW),
                        static_cast<float>(kTileH)},
                       "(no Android TV capture for this sub-state)", 20.0f, Weight::Normal,
                       0xFF888888u, Align::Center);
        } else {
            CGContextSaveGState(ctx);
            CGContextTranslateCTM(ctx, x, y + kTileH);
            CGContextScaleCTM(ctx, 1.0, -1.0);
            CGContextSetInterpolationQuality(ctx, kCGInterpolationHigh);
            CGContextDrawImage(ctx, CGRectMake(0, 0, kTileW, kTileH), img);
            CGContextRestoreGState(ctx);
        }
        CGColorRef border = makeColor(cs, 0x40FFFFFFu);
        CGContextSetStrokeColorWithColor(ctx, border);
        CGContextSetLineWidth(ctx, 1.0);
        CGContextStrokeRect(ctx, CGRectMake(x + 0.5, y + 0.5, kTileW - 1.0, kTileH - 1.0));
        CGColorRelease(border);
    };

    blitTile(left_img, kPad, kHeaderH);
    blitTile(right_img, kPad * 2 + kTileW, kHeaderH);

    CGImageRef out_img = CGBitmapContextCreateImage(ctx);
    bool ok = out_img && writeCgImageToPng(out_img, out_png_path);
    if (out_img) CGImageRelease(out_img);
    if (left_img) CGImageRelease(left_img);
    CGImageRelease(right_img);
    CGContextRelease(ctx);
    CGColorSpaceRelease(cs);
    return ok;
}

} // namespace streams::preview
