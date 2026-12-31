// macOS-only CoreGraphics/CoreText preview painter for inspecting Xbox `scene::Frame` output.
//
// Exists purely for local visual verification and side-by-side sheets against Android TV captures
// on macOS. Never compiled on Windows or Xbox (Windows uses `apps/xbox/windows/d2d_painter.*`).
#ifndef STREAMS_XBOX_PREVIEW_MAC_PAINTER_H
#define STREAMS_XBOX_PREVIEW_MAC_PAINTER_H

#include <string>
#include <unordered_map>

#include "../scene/scene.h"

namespace streams::preview {

using ImageCache = std::unordered_map<std::string, std::string>;

// Renders `frame` (1920x1080 reference canvas) into a 1920x1080 PNG file at `out_png_path`.
// Optional `asset_root` resolves local image URLs or relative fixture paths on disk.
bool renderPng(const streams::scene::Frame &frame, const std::string &out_png_path,
               const std::string &asset_root = std::string());

// Renders `frame` using encoded image bytes fetched over HTTP (keyed by URL) before falling back
// to `asset_root` on disk.
bool renderPngWithImages(const streams::scene::Frame &frame, const std::string &out_png_path,
                         const ImageCache &images,
                         const std::string &asset_root = std::string());

// Rasterises `frame` to a 1920x1080 in-memory RGBA bitmap using the exact CoreGraphics/CoreText
// path without PNG compression or disk I/O (used to benchmark press-to-picture latency).
bool rasteriseFrameWithImages(const streams::scene::Frame &frame, const ImageCache &images,
                              const std::string &asset_root = std::string());

// Composes a labelled side-by-side comparison PNG (Android TV reference on the left, Xbox rendered
// frame on the right) at 1920x620 so both screens are inspected at once.
bool composeSheet(const std::string &left_png_path, const std::string &right_png_path,
                  const std::string &out_png_path, const std::string &title,
                  const std::string &left_label = "Android TV (recorded)",
                  const std::string &right_label = "Xbox (scene -> CoreGraphics)");

} // namespace streams::preview

#endif // STREAMS_XBOX_PREVIEW_MAC_PAINTER_H
