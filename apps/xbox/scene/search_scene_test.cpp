// Unit tests for Search scene (7-across LetterGrid, suggestions, genres, 4-across poster results, RTL).
#include <cassert>
#include <iostream>
#include <map>
#include <string>
#include <vector>

#include "search_scene.h"

using namespace streams::scene;
namespace paint = streams::paint;

int main() {
    std::map<std::string, std::string> words = {
        {"nav.search", "Search"},
        {"search.recommended", "Recommended"},
        {"search.empty", "No results for \"{query}\""},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    streams::search::Search s;
    s.setNav({{"Home", "home"}, {"Series", "series"}, {"Films", "films"}},
             {{"Action", "action"}, {"Comedy", "comedy"}}, "Test", true, 0);
    s.setText("a");
    int sg = s.nextSuggestGeneration();
    s.landSuggestions(sg, {"Amtor Meadfel", "Ammor Lanmir", "Amzal Statgan", "Amsun Compard"});

    std::vector<streams::place::Feed::Card> res;
    for (int i = 0; i < 20; ++i) {
        streams::place::Feed::Card c;
        c.key = "mv:s" + std::to_string(i);
        c.name = "Result " + std::to_string(i);
        res.push_back(c);
    }
    int qg = s.nextSearchGeneration();
    s.landResults(qg, res, false);

    streams::place::Feed::Who who{"Test", "", false};
    Frame frame;
    buildSearchScene(frame, {&s, &who}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    // Letter 'a' is focused in LetterGrid (line 1, col 0).
    assert(countFocused(frame, Role::KeyCap) == 1);

    // 20 results -> only visible rows emitted (rows 0 and 1 -> 8 tiles, off-screen culled!).
    // Typed query shows plain text at Grid::LEFT with no duplicate magnifier icon.
    int tiles = 0;
    bool query_magnifier = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Tile) ++tiles;
        if (c.kind == Kind::Icon && c.icon == IconId::Search &&
            c.rect.x >= static_cast<float>(paint::Grid::LEFT) && c.rect.y >= 120.0f) {
            query_magnifier = true;
        }
    }
    assert(tiles == 8);
    assert(!query_magnifier);

    // RTL puts LetterGrid on the right half and results on the left half!
    ctx.rtl = true;
    frame.reset();
    buildSearchScene(frame, {&s, &who}, ctx);
    bool key_on_right = false;
    bool tile_on_left = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::KeyCap && c.focused && c.rect.x > 1300.0f) key_on_right = true;
        if (c.role == Role::Tile && c.rect.x < 1000.0f) tile_on_left = true;
    }
    assert(key_on_right && tile_on_left);
    std::cout << "  search letter grid, suggestions, results culling, and RTL ok\n";
    std::cout << "search_scene_test passed\n";
    return 0;
}
