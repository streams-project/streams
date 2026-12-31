#include "frame_schedule.h"

#include <cassert>
#include <cstdio>

int main() {
    streams::app::FrameSchedule frame;
    assert(frame.shouldDraw(true, false, false, false));
    for (int i = 0; i < 120; ++i) {
        assert(!frame.shouldDraw(true, false, false, false));
    }
    frame.invalidate();
    assert(!frame.shouldDraw(false, false, false, false));
    assert(frame.shouldDraw(true, false, false, false));
    assert(frame.shouldDraw(true, true, false, false));
    assert(frame.shouldDraw(true, true, false, false));
    assert(frame.shouldDraw(true, false, false, false));
    assert(!frame.shouldDraw(true, false, false, false));
    assert(frame.shouldDraw(true, false, true, false));
    assert(frame.shouldDraw(true, false, false, true));
    assert(!frame.shouldDraw(true, false, false, false));
    std::puts("idle, visibility, animation completion, new video and artwork redraw held");
}
