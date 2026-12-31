// Title Page scenes: Summary (backdrop, logo, facts, story, credits, reactions, menu),
// More Like This (4-across poster grid), and Reminder panel.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/title/{TitlePage,Reactions,MoreLike}.kt`
// and `reminder/ReminderView.java`. Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_TITLE_H
#define STREAMS_XBOX_SCENE_TITLE_H

#include <string_view>

#include "../surfaces/remote/title.h"
#include "scene.h"

namespace streams::scene {

struct TitleSceneView {
    const streams::title::Title *title = nullptr;
    // Optional: set true when the title is not yet released (`available_from` present) and
    // whether the viewer has already set a reminder.
    bool show_remind_line = false;
    bool reminded = false;
};

struct ReminderSceneView {
    std::string_view title_name;
    std::string_view coming_words;
    std::string_view poster_url;
    bool reminded = false;
    int focus = 0; // 0 = toggle reminder, 1 = back
};

// Draws Title Summary or More Like This depending on `view.title->page()` (Episodes is in
// `episodes_scene.h`).
void buildTitleScene(Frame &frame, const TitleSceneView &view, const Context &ctx);

// Draws the Reminder panel (`reminder/ReminderView.java`).
void buildReminderScene(Frame &frame, const ReminderSceneView &view, const Context &ctx);

// Shared helper used by Title Summary and Episodes to format genre/year/length facts cleanly.
void drawTitleFacts(Frame &frame, const streams::title::Detail &detail, float logical_x,
                    float logical_y, float max_w, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_TITLE_H
