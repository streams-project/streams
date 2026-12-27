//! Help Centre screen (`/help`): topics, search, articles, policies, contact info, and network check.

use contract::address;
use contract::help::{HelpBlockKind, HelpLine, HelpSection};

use super::door;
use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, Surface, sizes};

fn join_line(line: &HelpLine) -> String {
    line.runs
        .iter()
        .map(|run| run.text.as_str())
        .collect::<Vec<_>>()
        .join("")
}

/// Approximate height of rendered help sections for scrolling.
fn sections_height(sections: &[HelpSection]) -> f64 {
    let mut h = 0.0;
    for section in sections {
        if section.title.is_some() {
            h += 34.0;
        }
        for block in &section.blocks {
            for line in &block.lines {
                let text = join_line(line);
                let lines = ((text.chars().count() as f64) / 72.0).ceil().max(1.0);
                h += lines * 22.0 + 10.0;
            }
            h += 8.0;
        }
        h += 14.0;
    }
    h
}

/// Total vertical height of the Help screen for wheel scrolling.
pub(super) fn page_high(surface: &Surface, _window: super::Window) -> f64 {
    let mut h = sizes::BAR_HIGH + 200.0;
    if let Some(article) = &surface.help_article {
        h += 80.0 + sections_height(&article.sections) + (article.related.len() as f64) * 52.0;
    } else if let Some(policy) = &surface.help_policy {
        h += 80.0 + sections_height(&policy.sections);
    } else if let Some(home) = &surface.help_home {
        if let Some(res) = &surface.help_results {
            h += 44.0 + (res.articles.len() as f64) * 56.0;
        }
        h += 44.0 + (home.popular.len() as f64) * 56.0;
        for topic in &home.topics {
            h += 42.0;
            for group in &topic.groups {
                h += 34.0 + (group.articles.len() as f64) * 56.0;
            }
        }
        if !home.policies.is_empty() {
            h += 44.0 + (home.policies.len() as f64) * 56.0;
        }
        h += 180.0;
    } else {
        h += 240.0;
    }
    h + sizes::ROW_GAP
}

fn draw_link_row(scene: &mut Scene, rect: Rect, title: &str, summary: Option<&str>, ask: Ask) {
    scene.add(
        Part::plate(rect, Ink::Surface, Corner::Field)
            .border(Ink::Text, 0.08, 1.0)
            .touched(Touch::Does(ask))
            .saying(title),
    );
    let text_w = (rect.wide - 52.0).max(40.0);
    if let Some(sub) = summary.filter(|s| !s.trim().is_empty()) {
        scene.add(Part::words(
            Rect::new(rect.x + 16.0, rect.y + 8.0, text_w, 20.0),
            Ink::Text,
            title,
            15.0,
            600,
        ));
        scene.add(Part::words(
            Rect::new(rect.x + 16.0, rect.y + 29.0, text_w, 18.0),
            Ink::Muted,
            sub,
            12.5,
            400,
        ));
    } else {
        scene.add(Part::words(
            Rect::new(
                rect.x + 16.0,
                rect.y + (rect.high - 20.0) / 2.0,
                text_w,
                20.0,
            ),
            Ink::Text,
            title,
            15.0,
            500,
        ));
    }
    scene.add(Part::glyph(
        Rect::new(
            rect.right() - 30.0,
            rect.y + (rect.high - 16.0) / 2.0,
            16.0,
            16.0,
        ),
        Ink::Muted,
        Glyph::ChevronRight,
    ));
}

fn draw_sections(
    scene: &mut Scene,
    col_x: f64,
    col_wide: f64,
    y: &mut f64,
    sections: &[HelpSection],
) {
    for section in sections {
        if let Some(title) = section.title.as_deref().filter(|s| !s.is_empty()) {
            scene.add(
                Part::words(
                    Rect::new(col_x, *y, col_wide, 26.0),
                    Ink::Text,
                    title,
                    18.0,
                    600,
                )
                .displayed(),
            );
            *y += 32.0;
        }
        for block in &section.blocks {
            let is_note = block.kind == HelpBlockKind::Note;
            let note_start_idx = scene.parts.len();
            let note_top = *y;
            if is_note {
                *y += 10.0;
            }
            for (idx, line) in block.lines.iter().enumerate() {
                let raw = join_line(line);
                if raw.trim().is_empty() {
                    continue;
                }
                let text = match block.kind {
                    HelpBlockKind::Steps => format!("{}. {raw}", idx + 1),
                    HelpBlockKind::List => format!("•  {raw}"),
                    _ => raw,
                };
                let (font_size, weight, ink) = match block.kind {
                    HelpBlockKind::Heading => (16.0, 600, Ink::Text),
                    HelpBlockKind::Note => (14.0, 400, Ink::Muted),
                    _ => (14.5, 400, Ink::Text),
                };
                let est_lines = ((text.chars().count() as f64)
                    / ((col_wide - 32.0) / 8.2).max(24.0))
                .ceil()
                .max(1.0);
                let line_h = (est_lines * 21.0).max(22.0);
                let x = if is_note { col_x + 16.0 } else { col_x };
                let w = if is_note {
                    (col_wide - 32.0).max(40.0)
                } else {
                    col_wide
                };
                scene.add(Part::words(
                    Rect::new(x, *y, w, line_h),
                    ink,
                    text,
                    font_size,
                    weight,
                ));
                *y += line_h + 8.0;
            }
            if is_note && *y > note_top + 10.0 {
                let note_rect = Rect::new(col_x, note_top, col_wide, (*y - note_top) + 4.0);
                scene.parts.insert(
                    note_start_idx,
                    Part::plate(note_rect, Ink::Raised, Corner::Field)
                        .opacity(0.42)
                        .border(Ink::Accent, 0.45, 1.0),
                );
                *y += 10.0;
            }
            *y += 6.0;
        }
        *y += 10.0;
    }
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let col_wide = sizes::content(wide).min(880.0);
    let col_x = ((wide - col_wide) / 2.0).max(margin);
    let mut y = sizes::BAR_HIGH + 28.0 - surface.down;

    let in_subpage = surface.help_article.is_some()
        || surface.help_policy.is_some()
        || surface.help_results.is_some();
    let back_ask = if in_subpage {
        Ask::Local(LocalMove::HelpBack)
    } else {
        Ask::Go(address::HOME.to_owned())
    };
    let back_rect = Rect::new(col_x, y, 40.0, 40.0);
    scene.add(
        Part::plate(back_rect, Ink::Raised, Corner::Button)
            .opacity(0.85)
            .border(Ink::Text, 0.12, 1.0)
            .touched(Touch::Does(back_ask))
            .saying(surface.text("common.back")),
    );
    scene.add(Part::glyph(
        Rect::new(back_rect.x + 10.0, back_rect.y + 10.0, 20.0, 20.0),
        Ink::Text,
        Glyph::Back,
    ));

    let (head_size, head_high) = sizes::row_title(wide);
    scene.add(
        Part::words(
            Rect::new(
                col_x + 54.0,
                y + (40.0 - head_high) / 2.0,
                (col_wide - 60.0).max(80.0),
                head_high,
            ),
            Ink::Text,
            surface.text("help.centre"),
            head_size.max(24.0),
            600,
        )
        .displayed(),
    );
    y += 50.0;

    scene.add(Part::words(
        Rect::new(col_x, y, col_wide, 22.0),
        Ink::Muted,
        surface.text("help.intro"),
        14.5,
        400,
    ));
    y += 30.0;

    // Search row.
    let pill = sizes::pill(wide);
    let (_, line_high) = sizes::body_type(wide);
    let btn_wide = (col_wide * 0.22).clamp(92.0, 148.0);
    let field_wide = (col_wide - btn_wide - sizes::GUTTER).max(100.0);
    let used = door::field(
        surface,
        scene,
        Rect::new(col_x, y, field_wide, 0.0),
        Field::HelpSearch,
        "nav.search",
    );
    let search_btn = Rect::new(
        col_x + field_wide + sizes::GUTTER,
        y + line_high,
        btn_wide,
        pill,
    );
    scene.add(
        Part::plate(search_btn, Ink::Accent, Corner::Button)
            .touched(Touch::Does(surface.help_search_ask()))
            .saying(surface.text("nav.search")),
    );
    scene.add(
        Part::words(
            search_btn,
            Ink::AccentText,
            surface.text("nav.search"),
            15.0,
            600,
        )
        .middle(),
    );
    y += used + 24.0;

    // Article view.
    if let Some(article) = &surface.help_article {
        scene.add(
            Part::words(
                Rect::new(col_x, y, col_wide, 30.0),
                Ink::Text,
                article.title.clone(),
                22.0,
                600,
            )
            .displayed(),
        );
        y += 40.0;
        draw_sections(scene, col_x, col_wide, &mut y, &article.sections);
        if !article.related.is_empty() {
            y += 12.0;
            for link in &article.related {
                draw_link_row(
                    scene,
                    Rect::new(col_x, y, col_wide, 48.0),
                    &link.title,
                    link.summary.as_deref(),
                    Ask::Local(LocalMove::OpenHelpArticle(link.slug.clone())),
                );
                y += 56.0;
            }
        }
        return;
    }

    // Policy view.
    if let Some(policy) = &surface.help_policy {
        scene.add(
            Part::words(
                Rect::new(col_x, y, col_wide, 30.0),
                Ink::Text,
                policy.title.clone(),
                22.0,
                600,
            )
            .displayed(),
        );
        y += 36.0;
        if let Some(updated) = &policy.updated {
            scene.add(Part::words(
                Rect::new(col_x, y, col_wide, 20.0),
                Ink::Muted,
                updated.clone(),
                13.0,
                400,
            ));
            y += 28.0;
        }
        draw_sections(scene, col_x, col_wide, &mut y, &policy.sections);
        return;
    }

    // Search results (if any) — dedicated result list cleanly separated from Help Home.
    if let Some(results) = &surface.help_results {
        if results.articles.is_empty() {
            let empty_card = Rect::new(col_x, y, col_wide, 72.0);
            scene.add(Part::plate(empty_card, Ink::Surface, Corner::Card).border(
                Ink::Text,
                0.08,
                1.0,
            ));
            scene.add(Part::words(
                Rect::new(
                    empty_card.x + 18.0,
                    empty_card.y + 24.0,
                    empty_card.wide - 36.0,
                    24.0,
                ),
                Ink::Muted,
                surface.text("error.not_found"),
                14.5,
                400,
            ));
        } else {
            for link in &results.articles {
                draw_link_row(
                    scene,
                    Rect::new(col_x, y, col_wide, 54.0),
                    &link.title,
                    link.summary.as_deref(),
                    Ask::Local(LocalMove::OpenHelpArticle(link.slug.clone())),
                );
                y += 62.0;
            }
        }
        return;
    }

    if surface.help_unavailable {
        let card = Rect::new(col_x, y, col_wide, 72.0);
        scene.add(Part::plate(card, Ink::Surface, Corner::Card).border(Ink::Text, 0.08, 1.0));
        scene.add(Part::words(
            Rect::new(card.x + 18.0, card.y + 24.0, card.wide - 36.0, 24.0),
            Ink::Muted,
            surface.text("help.off"),
            15.0,
            500,
        ));
        y += 90.0;
    } else if let Some(home) = &surface.help_home {
        if !home.popular.is_empty() {
            for link in &home.popular {
                draw_link_row(
                    scene,
                    Rect::new(col_x, y, col_wide, 54.0),
                    &link.title,
                    link.summary.as_deref(),
                    Ask::Local(LocalMove::OpenHelpArticle(link.slug.clone())),
                );
                y += 62.0;
            }
            y += 14.0;
        }
        for topic in &home.topics {
            scene.add(
                Part::words(
                    Rect::new(col_x, y, col_wide, 26.0),
                    Ink::Text,
                    topic.title.clone(),
                    18.0,
                    600,
                )
                .displayed(),
            );
            y += 34.0;
            for group in &topic.groups {
                if !group.title.is_empty() {
                    scene.add(Part::words(
                        Rect::new(col_x, y, col_wide, 20.0),
                        Ink::Muted,
                        group.title.clone(),
                        13.5,
                        500,
                    ));
                    y += 26.0;
                }
                for link in &group.articles {
                    draw_link_row(
                        scene,
                        Rect::new(col_x, y, col_wide, 52.0),
                        &link.title,
                        link.summary.as_deref(),
                        Ask::Local(LocalMove::OpenHelpArticle(link.slug.clone())),
                    );
                    y += 60.0;
                }
            }
            y += 12.0;
        }
        if !home.policies.is_empty() {
            scene.add(
                Part::words(
                    Rect::new(col_x, y, col_wide, 26.0),
                    Ink::Text,
                    surface.text("help.policies"),
                    18.0,
                    600,
                )
                .displayed(),
            );
            y += 34.0;
            for policy in &home.policies {
                draw_link_row(
                    scene,
                    Rect::new(col_x, y, col_wide, 48.0),
                    &policy.title,
                    None,
                    Ask::Local(LocalMove::OpenHelpPolicy(policy.id.clone())),
                );
                y += 56.0;
            }
            y += 12.0;
        }
    } else if !surface.help_loaded {
        scene.add(Part::words(
            Rect::new(col_x, y, col_wide, 24.0),
            Ink::Muted,
            surface.text("say.loading"),
            15.0,
            400,
        ));
        y += 36.0;
    }

    // Network diagnostics & support contact footer card.
    let footer_h = if surface.help_net_status.is_some() {
        156.0
    } else {
        128.0
    };
    let footer = Rect::new(col_x, y, col_wide, footer_h);
    scene.add(Part::plate(footer, Ink::Surface, Corner::Card).border(Ink::Text, 0.08, 1.0));
    let mut fy = footer.y + 16.0;
    let check_label = surface.text("help.check");
    let check_w =
        ((check_label.chars().count() as f64) * 7.8 + 56.0).clamp(168.0, footer.wide - 32.0);
    let check_btn = Rect::new(footer.x + 16.0, fy, check_w, 40.0);
    scene.add(
        Part::plate(check_btn, Ink::Raised, Corner::Button)
            .border(Ink::Text, 0.14, 1.0)
            .touched(Touch::Does(Ask::Local(LocalMove::CheckNetwork)))
            .saying(check_label.clone()),
    );
    scene.add(Part::glyph(
        Rect::new(check_btn.x + 12.0, check_btn.y + 11.0, 18.0, 18.0),
        Ink::Text,
        Glyph::Refresh,
    ));
    scene.add(Part::words(
        Rect::new(
            check_btn.x + 38.0,
            check_btn.y + 10.0,
            check_btn.wide - 46.0,
            20.0,
        ),
        Ink::Text,
        check_label,
        14.0,
        500,
    ));
    fy += 48.0;

    if let Some(status_text) = &surface.help_net_status {
        scene.add(Part::words(
            Rect::new(footer.x + 16.0, fy, footer.wide - 32.0, 20.0),
            Ink::Text,
            status_text.clone(),
            13.5,
            500,
        ));
        fy += 26.0;
    }

    let contact = surface
        .hello
        .as_ref()
        .map(|h| h.brand.support_email.trim())
        .filter(|s| !s.is_empty())
        .map(|email| format!("{}  {}", surface.text("help.contact.hint"), email))
        .unwrap_or_else(|| surface.text("help.contact.none"));
    scene.add(Part::words(
        Rect::new(footer.x + 16.0, fy, footer.wide - 32.0, 22.0),
        Ink::Muted,
        contact,
        13.5,
        400,
    ));
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{RouteTarget, Target, View};
    use contract::help::{HelpArticle, HelpHome, HelpPolicy, HelpResults};
    use contract::screen::ScreenName;

    use super::super::reading::{english, on_the_wire};
    use super::super::scene::Field;
    use super::super::{Ask, Surface, Window};
    use crate::host::{Reply, Turn};

    fn open_help() -> (Surface, Vec<Ask>) {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Help),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            ..View::default()
        });
        let asks = surface.apply(&turn);
        (surface, asks)
    }

    #[test]
    fn help_centre_fetches_home_articles_policies_search_and_network_check() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let (mut surface, asks) = open_help();
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/help?lang=en")),
            "opening Help must request /v1/help?lang=en: {asks:?}"
        );

        let mut home_turn = Turn::default();
        home_turn.replies.push(Reply {
            request: "surface.help.home".to_owned(),
            status: 200,
            elapsed_ms: 12,
            body: on_the_wire::<HelpHome>(
                r#"{
                    "topics": [
                        {
                            "id": "playback",
                            "title": "Watching & Playback",
                            "groups": [
                                {
                                    "id": "subs",
                                    "title": "Subtitles",
                                    "articles": [
                                        {"slug": "subtitles-guide", "title": "How to use subtitles", "summary": "Turn subtitles on or off"}
                                    ]
                                }
                            ]
                        }
                    ],
                    "popular": [
                        {"slug": "getting-started", "title": "Getting Started", "summary": "Quick setup"}
                    ],
                    "policies": [
                        {"id": "privacy", "title": "Privacy Statement"}
                    ]
                }"#,
            ),
        });
        let _ = surface.apply(&home_turn);
        let scene = surface.draw(window);
        assert!(scene.says(&book["help.centre"]));
        assert!(scene.says("Getting Started"));
        assert!(scene.says("How to use subtitles"));
        assert!(scene.says("Privacy Statement"));
        assert!(scene.outside().is_empty());

        // Open an article.
        let art_asks = surface.press(window, "Getting Started");
        assert!(
            art_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/help/articles/getting-started?lang=en"
            )),
            "clicking article must fetch /v1/help/articles/getting-started?lang=en: {art_asks:?}"
        );
        let mut art_turn = Turn::default();
        art_turn.replies.push(Reply {
            request: "surface.help.article".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpArticle>(
                r#"{
                    "slug": "getting-started",
                    "title": "Getting Started",
                    "sections": [
                        {
                            "title": "First Steps",
                            "folded": false,
                            "blocks": [
                                {"kind": "paragraph", "lines": [{"runs": [{"text": "Pick any title to watch."}]}]}
                            ]
                        }
                    ],
                    "related": []
                }"#,
            ),
        });
        let _ = surface.apply(&art_turn);
        let art_scene = surface.draw(window);
        assert!(art_scene.says("First Steps"));
        assert!(art_scene.says("Pick any title to watch."));

        // Back returns to Help Home.
        let _ = surface.press(window, &book["common.back"]);
        assert!(surface.draw(window).says("Privacy Statement"));

        // Open a policy.
        let pol_asks = surface.press(window, "Privacy Statement");
        assert!(
            pol_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/help/policies/privacy?lang=en"
            )),
            "clicking policy must fetch /v1/help/policies/privacy?lang=en: {pol_asks:?}"
        );
        let mut pol_turn = Turn::default();
        pol_turn.replies.push(Reply {
            request: "surface.help.policy".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpPolicy>(
                r#"{
                    "id": "privacy",
                    "title": "Privacy Statement",
                    "updated": "2026-12-01",
                    "sections": []
                }"#,
            ),
        });
        let _ = surface.apply(&pol_turn);
        assert!(surface.draw(window).says("2026-12-01"));
        let _ = surface.press(window, &book["common.back"]);

        // Search help articles.
        surface.write(Field::HelpSearch, "subtitles");
        let search_asks = surface.submit();
        assert!(
            search_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/help/search?q=subtitles&lang=en"
            )),
            "submitting help search must fetch /v1/help/search: {search_asks:?}"
        );
        let mut res_turn = Turn::default();
        res_turn.replies.push(Reply {
            request: "surface.help.search".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpResults>(
                r#"{"articles":[{"slug":"subtitles-guide","title":"Subtitle Fix"}]}"#,
            ),
        });
        let _ = surface.apply(&res_turn);
        assert!(surface.draw(window).says("Subtitle Fix"));

        // Back clears search results and returns to Help Home.
        let _ = surface.press(window, &book["common.back"]);

        // Network check calls /v1/hello.
        let net_asks = surface.press(window, &book["help.check"]);
        assert!(
            net_asks
                .iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/hello")),
            "network check must call /v1/hello: {net_asks:?}"
        );
    }

    #[test]
    fn help_unavailable_renders_honest_off_message() {
        let book = english();
        let (mut surface, _) = open_help();
        let mut err_turn = Turn::default();
        err_turn.replies.push(Reply {
            request: "surface.help.home".to_owned(),
            status: 404,
            elapsed_ms: 4,
            body: Vec::new(),
        });
        let _ = surface.apply(&err_turn);
        let scene = surface.draw(Window::new(1280.0, 800.0));
        assert!(scene.says(&book["help.off"]));
    }

    #[test]
    fn every_label_help_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "error.not_found",
            "help.centre",
            "help.check",
            "help.check.fail",
            "help.check.ok",
            "help.contact.hint",
            "help.contact.none",
            "help.intro",
            "help.off",
            "help.policies",
            "nav.search",
            "say.loading",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }
}
