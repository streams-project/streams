// Waiting, Empty, Problem (NotFound / Upgrade / Offline), and Lost (unreachable server) scenes.
//
// Matches Android TV:
//   - Waiting: `browse/WaitingView.java` (pure black body + lit TopBar when tabs exist)
//   - Empty:   `browse/BrowseView.java:114-117` (optional TopBar + 32px Muted centred message)
//   - Problem: `help/Problem.kt:36-156` (52px Bold heading, 32px Muted line, optional focused Pill)
//   - Lost:    `app/Lost.kt:79-143` (44px Bold trouble, 32px white(75) server always drawn, white
//              capsule retry button always drawn, with offline-words fallback)
#ifndef STREAMS_XBOX_SCENE_STATUS_SCENE_H
#define STREAMS_XBOX_SCENE_STATUS_SCENE_H

#include <string_view>

#include "../surfaces/remote/help.h"
#include "../surfaces/remote/place.h"
#include "scene.h"

namespace streams::scene {

// Draws the Waiting screen (`WaitingView.java`): `Ink::BACK` + lit destination TopBar (focus = -1)
// when `feed.tabs` is non-empty, and pure `Ink::BACK` alone when no tabs are known yet.
void buildWaitingScene(Frame &frame, const streams::place::Feed &feed, const Context &ctx);

// Draws an Empty page (`BrowseView.java:114-117`): `Ink::BACK`, optional TopBar (pass `nullptr`
// for a standalone empty state), and a centred 32px `Ink::MUTED` message.
void buildEmptyScene(Frame &frame, const streams::place::Feed *feed, int bar_focus,
                     std::string_view message, const Context &ctx);

// Draws a Problem screen (`Problem.kt:36-90`) from pre-resolved strings (zero allocations).
void buildProblemScene(Frame &frame, std::string_view heading, std::string_view line,
                       std::string_view button, const Context &ctx);

// Draws a `streams::help::Problem` (`NotFound`, `Upgrade`, `Offline`) resolving labels via `words`.
void buildProblemScene(Frame &frame, const streams::help::Problem &problem,
                       const streams::help::Words &words, const Context &ctx);

// Draws the Lost (unreachable server) screen (`Lost.kt:79-143`) from pre-resolved strings
// (zero allocations). `server` and the focused retry capsule are always drawn.
void buildLostScene(Frame &frame, std::string_view trouble, std::string_view server,
                    std::string_view again, const Context &ctx);

// Draws the Lost screen resolving `error.no_server` and `say.try_again` from `words`, falling
// back to `offline_words` (`error.no_server` and `problem.retry`) before the server responds.
void buildLostScene(Frame &frame, std::string_view server, const streams::help::Words &words,
                    const streams::help::Words *offline_words, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_STATUS_SCENE_H
