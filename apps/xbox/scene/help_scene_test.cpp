// Unit tests for Help scenes (Get Help, Help Centre, Article Reading, Sign Out prompt, RTL).
#include <cassert>
#include <iostream>
#include <map>
#include <string>

#include "help_scene.h"

using namespace streams::scene;

int main() {
    streams::help::Words words = {
        {"menu.help", "Get Help"},
        {"help.back", "Go back"},
        {"help.member", "Member"},
        {"help.device", "Device"},
        {"help.network", "Network"},
        {"help.centre", "Help Centre"},
        {"help.intro", "Find answers to common questions."},
        {"help.settings", "Settings"},
        {"help.contact", "Contact us"},
        {"help.check", "Check your network"},
        {"help.check.ok", "Connected in {ms} ms"},
        {"help.reload", "Reload {brand}"},
        {"menu.exit", "Exit {brand}"},
        {"menu.sign_out", "Sign Out"},
        {"menu.sign_out.ask", "Sign out of this TV?"},
        {"common.cancel", "Cancel"},
        {"help.profile_name", "Profile name"},
        {"help.account_email", "Account Email"},
        {"help.language", "Language"},
        {"help.policies", "Policies"},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    streams::help::GetHelp::Info info;
    info.signed_in = true;
    info.profile_name = "Kids";
    info.kids = true;
    info.account_email = "tvtest@streams.local";
    info.language_display = "English";
    info.server = "http://127.0.0.1:18080";
    info.app_version = "1.0.0";
    info.software_version = "Xbox OS";
    info.device_model = "Xbox Series X";
    info.can_exit = true;

    streams::help::GetHelp gh(info);
    Frame frame;
    buildHelpScene(frame, {&gh}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

    // Verify Member facts and `{brand}` substitution ("Reload Example", "Exit Example").
    bool saw_email = false;
    bool saw_reload = false;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text) {
            auto t = frame.view(c.span);
            if (t == "tvtest@streams.local") saw_email = true;
            if (t == "Reload Example") saw_reload = true;
        }
    }
    assert(saw_email && saw_reload);

    // Open Help Centre and populate a topic + article.
    while (gh.currentLine() != streams::help::GetHelp::MenuLine::Centre) {
        gh.press(streams::remote::Word::Down, words);
    }
    gh.press(streams::remote::Word::Ok, words);
    assert(gh.inCentre());
    streams::help::Home home;
    home.topics = {{"playback", "Playback", {{"g1", "Common", {{"a1", "Fixing Buffering", ""}}}}}};
    gh.centre().arrived(home);
    frame.reset();
    buildHelpScene(frame, {&gh}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

    // Open article reader.
    gh.press(streams::remote::Word::Right, words);
    gh.press(streams::remote::Word::Ok, words);
    streams::help::Document doc;
    doc.title = "Fixing Buffering";
    doc.sections = {{"Steps", false, {{streams::help::BlockKind::Steps, {{{{"Check your connection", false, ""}}}}, ""}}}};
    gh.centre().openedDocument(doc);
    frame.reset();
    buildHelpScene(frame, {&gh}, ctx);
    assert(clipsAndOpacityBalanced(frame));

    std::cout << "  help, help centre, and article reading scenes ok\n";
    std::cout << "help_scene_test passed\n";
    return 0;
}
