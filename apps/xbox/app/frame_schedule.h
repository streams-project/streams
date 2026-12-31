#pragma once

namespace streams::app {

class FrameSchedule {
public:
    void invalidate() { dirty_ = true; }

    bool shouldDraw(bool visible, bool moving, bool new_video, bool artwork_due) {
        if (!visible) return false;
        // Draw the settled position once after the last moving frame.
        const bool draw = dirty_ || moving || was_moving_ || new_video || artwork_due;
        dirty_ = false;
        was_moving_ = moving;
        return draw;
    }

private:
    bool dirty_ = true;
    bool was_moving_ = false;
};

} // namespace streams::app
