// Notifications scene: heading, empty state, and full-width 1660x261 rounded notice cards.
//
// Twin of `apps/android/surfaces/tv/src/main/java/streams/tv/notifications/NoticesView.java`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_NOTIFICATIONS_H
#define STREAMS_XBOX_SCENE_NOTIFICATIONS_H

#include "../surfaces/remote/notifications.h"
#include "scene.h"

namespace streams::scene {

struct NotificationsSceneView {
    const streams::notifications::Spot *spot = nullptr;
};

void buildNotificationsScene(Frame &frame, const NotificationsSceneView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_NOTIFICATIONS_H
