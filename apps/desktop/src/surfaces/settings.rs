//! Account & Settings hierarchy following `09-account-settings-hierarchy-desktop-web.md`.
//!
//! Splits desktop settings cleanly behind a left sidebar (Account / Overview, Playback & Languages,
//! Devices, Security & Account Deletion, plus quick links to Downloads and Help Centre). Kids
//! profiles never see account/security/devices controls, and destructive actions (`DELETE /v1/account`,
//! device removals, sign out everywhere, clear history) require explicit confirmation plus step-up
//! identity confirmation (`/v1/auth/confirm`) whenever the server returns `ErrorCode::StepUpRequired`.

use contract::address;
use contract::core_msg::Action;

use super::door;
use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, Surface, sizes};

/// Active section in the desktop settings hierarchy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Overview,
    Playback,
    Devices,
    Security,
}

/// Pending destructive confirmation shown inline before dispatching the mutation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    ClearHistory,
    SignOutEverywhere,
    DeleteAccount,
    RemoveOtherDevices,
    RemoveDevice(String),
}

/// Action automatically retried after `/v1/auth/confirm` succeeds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepUpRetry {
    LoadDevices,
    DeleteAccount,
    RemoveOtherDevices,
    RemoveDevice(String),
}

/// Effective tab respecting fail-closed Kids and signed-out permissions.
fn effective_tab(surface: &Surface) -> SettingsTab {
    if surface.active_profile_is_adult() {
        surface.settings_tab
    } else {
        SettingsTab::Playback
    }
}

/// Total vertical height of the Settings screen for wheel scrolling.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let devices_h = (surface.devices.len() as f64) * 64.0;
    let base = if window.wide < 840.0 { 860.0 } else { 700.0 };
    sizes::BAR_HIGH + base + devices_h
}

fn nav_row(scene: &mut Scene, rect: Rect, label: &str, active: bool, ask: Ask) {
    if active {
        scene.add(
            Part::plate(rect, Ink::Text, Corner::Field)
                .opacity(0.14)
                .border(Ink::Text, 0.16, 1.0)
                .touched(Touch::Does(ask))
                .saying(label),
        );
    } else {
        scene.add(
            Part::plate(rect, Ink::Surface, Corner::Field)
                .opacity(0.01)
                .touched(Touch::Does(ask))
                .saying(label),
        );
    }
    scene.add(Part::words(
        Rect::new(
            rect.x + 14.0,
            rect.y + (rect.high - 20.0) / 2.0,
            rect.wide - 28.0,
            20.0,
        ),
        if active { Ink::Text } else { Ink::Muted },
        label,
        14.5,
        if active { 600 } else { 400 },
    ));
}

fn action_row(
    scene: &mut Scene,
    rect: Rect,
    label: &str,
    subtitle: Option<&str>,
    ink: Ink,
    ask: Ask,
) {
    scene.add(
        Part::plate(rect, Ink::Surface, Corner::Field)
            .border(Ink::Text, 0.08, 1.0)
            .touched(Touch::Does(ask))
            .saying(label),
    );
    let text_w = (rect.wide - 52.0).max(60.0);
    if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
        scene.add(Part::words(
            Rect::new(rect.x + 16.0, rect.y + 8.0, text_w, 20.0),
            ink,
            label,
            15.0,
            600,
        ));
        scene.add(Part::words(
            Rect::new(rect.x + 16.0, rect.y + 30.0, text_w, 18.0),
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
            ink,
            label,
            15.0,
            500,
        ));
    }
    scene.add(Part::glyph(
        Rect::new(
            rect.right() - 28.0,
            rect.y + (rect.high - 16.0) / 2.0,
            16.0,
            16.0,
        ),
        Ink::Muted,
        Glyph::ChevronRight,
    ));
}

fn confirm_card(
    surface: &Surface,
    scene: &mut Scene,
    col_x: f64,
    col_wide: f64,
    y: &mut f64,
    prompt_key: &str,
    danger: bool,
) {
    let card = Rect::new(col_x, *y, col_wide, 118.0);
    let border_ink = if danger { Ink::Join } else { Ink::Accent };
    scene.add(Part::plate(card, Ink::Raised, Corner::Card).border(border_ink, 0.55, 1.2));
    scene.add(Part::words(
        Rect::new(card.x + 16.0, card.y + 14.0, card.wide - 32.0, 42.0),
        Ink::Text,
        surface.text(prompt_key),
        14.5,
        500,
    ));
    let btn_w = ((card.wide - 44.0) / 2.0).clamp(88.0, 180.0);
    let btn_y = card.bottom() - 52.0;
    let done_rect = Rect::new(card.x + 16.0, btn_y, btn_w, 38.0);
    scene.add(
        Part::plate(
            done_rect,
            if danger { Ink::Join } else { Ink::Accent },
            Corner::Button,
        )
        .touched(Touch::Does(Ask::Local(LocalMove::ConfirmProceed)))
        .saying(surface.text("common.done")),
    );
    scene.add(
        Part::words(
            done_rect,
            if danger {
                Ink::JoinText
            } else {
                Ink::AccentText
            },
            surface.text("common.done"),
            14.0,
            600,
        )
        .middle(),
    );

    let cancel_rect = Rect::new(done_rect.right() + 10.0, btn_y, btn_w, 38.0);
    scene.add(
        Part::plate(cancel_rect, Ink::Surface, Corner::Button)
            .border(Ink::Text, 0.14, 1.0)
            .touched(Touch::Does(Ask::Local(LocalMove::ConfirmCancel)))
            .saying(surface.text("common.cancel")),
    );
    scene.add(
        Part::words(
            cancel_rect,
            Ink::Text,
            surface.text("common.cancel"),
            14.0,
            500,
        )
        .middle(),
    );
    *y += card.high + 16.0;
}

fn step_up_modal(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let high = scene.window.high;
    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, wide, high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.78)
        .touched(Touch::Does(Ask::Local(LocalMove::StepUpCancel)))
        .saying(surface.text("common.cancel")),
    );
    let pill = sizes::pill(wide);
    let (_, head_high) = sizes::row_title(wide);
    let (_, line_high) = sizes::body_type(wide);
    let inset = sizes::hero_inset(wide);
    let err_h = if surface.step_up_error {
        line_high + sizes::GUTTER
    } else {
        0.0
    };
    let card_h =
        head_high + err_h + (line_high + pill) + pill * 2.0 + sizes::GUTTER * 5.0 + inset * 2.0;
    let card = door::card(scene, card_h);
    scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.12, 1.0));
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += door::heading(scene, at, &surface.text("settings.confirm_identity")) + sizes::GUTTER;
    if surface.step_up_error {
        let key = if surface.step_up_use_code {
            "error.code"
        } else {
            "error.sign_in"
        };
        at.y += door::line(scene, at, Ink::Join, &surface.text(key)) + sizes::GUTTER;
    }
    if surface.step_up_use_code {
        at.y += door::field(surface, scene, at, Field::StepUpCode, "signin.code") + sizes::GUTTER;
    } else {
        at.y += door::field(surface, scene, at, Field::StepUpPassword, "signin.password")
            + sizes::GUTTER;
    }
    at.y += door::button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("common.done"),
        Ask::Local(LocalMove::StepUpSubmit),
    ) + sizes::GUTTER;

    let half = ((at.wide - sizes::GUTTER) / 2.0).max(80.0);
    let alt_label = if surface.step_up_use_code {
        surface.text("signin.password")
    } else {
        surface.text("signin.code.send")
    };
    door::button(
        scene,
        Rect::new(at.x, at.y, half, pill),
        Ink::Raised,
        Ink::Text,
        &alt_label,
        Ask::Local(LocalMove::StepUpToggleCode),
    );
    door::button(
        scene,
        Rect::new(at.x + half + sizes::GUTTER, at.y, half, pill),
        Ink::Raised,
        Ink::Text,
        &surface.text("common.cancel"),
        Ask::Local(LocalMove::StepUpCancel),
    );
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let total_wide = sizes::content(wide).min(1080.0);
    let left_x = ((wide - total_wide) / 2.0).max(margin);
    let top_y = sizes::BAR_HIGH + 28.0 - surface.down;
    let adult_member = surface.active_profile_is_adult();
    let tab = effective_tab(surface);

    let stacked = wide < 840.0;
    let (content_x, content_w, mut y) = if stacked {
        // Compact horizontal tab bar above content.
        let mut tx = left_x;
        let tab_h = 38.0;
        let tabs: Vec<(SettingsTab, &str)> = if adult_member {
            vec![
                (SettingsTab::Overview, "settings.title"),
                (SettingsTab::Playback, "settings.playback"),
                (SettingsTab::Devices, "settings.devices"),
                (SettingsTab::Security, "settings.account"),
            ]
        } else {
            vec![(SettingsTab::Playback, "settings.playback")]
        };
        let each = ((total_wide - (tabs.len().saturating_sub(1) as f64) * 6.0)
            / (tabs.len().max(1) as f64))
            .max(64.0);
        for (which, key) in tabs {
            nav_row(
                scene,
                Rect::new(tx, top_y, each, tab_h),
                &surface.text(key),
                tab == which,
                Ask::Local(LocalMove::SettingsTab(which)),
            );
            tx += each + 6.0;
        }
        (left_x, total_wide, top_y + tab_h + 20.0)
    } else {
        // Desktop two-column account hierarchy (`09-account-settings-hierarchy-desktop-web.md`).
        let rail_w = 236.0;
        let mut ry = top_y;

        // Back to Home button at top of sidebar.
        let back_rect = Rect::new(left_x, ry, rail_w, 40.0);
        scene.add(
            Part::plate(back_rect, Ink::Surface, Corner::Field)
                .border(Ink::Text, 0.10, 1.0)
                .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
                .saying(surface.text("common.back")),
        );
        scene.add(Part::glyph(
            Rect::new(back_rect.x + 12.0, back_rect.y + 11.0, 18.0, 18.0),
            Ink::Text,
            Glyph::Back,
        ));
        scene.add(Part::words(
            Rect::new(
                back_rect.x + 38.0,
                back_rect.y + 10.0,
                back_rect.wide - 46.0,
                20.0,
            ),
            Ink::Text,
            surface.text("nav.home"),
            14.0,
            500,
        ));
        ry += 56.0;

        if adult_member {
            nav_row(
                scene,
                Rect::new(left_x, ry, rail_w, 42.0),
                &surface.text("settings.title"),
                tab == SettingsTab::Overview,
                Ask::Local(LocalMove::SettingsTab(SettingsTab::Overview)),
            );
            ry += 46.0;
        }
        nav_row(
            scene,
            Rect::new(left_x, ry, rail_w, 42.0),
            &surface.text("settings.playback"),
            tab == SettingsTab::Playback,
            Ask::Local(LocalMove::SettingsTab(SettingsTab::Playback)),
        );
        ry += 46.0;
        if adult_member {
            nav_row(
                scene,
                Rect::new(left_x, ry, rail_w, 42.0),
                &surface.text("settings.devices"),
                tab == SettingsTab::Devices,
                Ask::Local(LocalMove::SettingsTab(SettingsTab::Devices)),
            );
            ry += 46.0;
            nav_row(
                scene,
                Rect::new(left_x, ry, rail_w, 42.0),
                &surface.text("settings.account"),
                tab == SettingsTab::Security,
                Ask::Local(LocalMove::SettingsTab(SettingsTab::Security)),
            );
            ry += 56.0;
        } else {
            ry += 10.0;
        }

        // Subtle divider + quick links to Downloads & Help Centre.
        scene.add(
            Part::plate(
                Rect::new(left_x + 8.0, ry, rail_w - 16.0, 1.0),
                Ink::Text,
                Corner::Square,
            )
            .opacity(0.10),
        );
        ry += 14.0;
        if surface.signed_in() {
            nav_row(
                scene,
                Rect::new(left_x, ry, rail_w, 40.0),
                &surface.text("downloads.title"),
                false,
                Ask::Local(LocalMove::OpenDownloads),
            );
            ry += 44.0;
        }
        nav_row(
            scene,
            Rect::new(left_x, ry, rail_w, 40.0),
            &surface.text("menu.help"),
            false,
            Ask::Go(address::HELP.to_owned()),
        );

        let cx = left_x + rail_w + 36.0;
        (cx, (total_wide - rail_w - 36.0).max(260.0), top_y)
    };

    let (head_size, head_high) = sizes::row_title(wide);

    match tab {
        SettingsTab::Overview => {
            scene.add(
                Part::words(
                    Rect::new(content_x, y, content_w, head_high),
                    Ink::Text,
                    surface.text("settings.title"),
                    head_size.max(26.0),
                    700,
                )
                .displayed(),
            );
            y += head_high + 18.0;

            // Account identity card.
            let id_card = Rect::new(content_x, y, content_w, 86.0);
            scene.add(Part::plate(id_card, Ink::Surface, Corner::Card).border(
                Ink::Text,
                0.08,
                1.0,
            ));
            let email = surface
                .session
                .as_ref()
                .and_then(|s| s.email.as_deref())
                .unwrap_or("");
            scene.add(Part::words(
                Rect::new(
                    id_card.x + 18.0,
                    id_card.y + 16.0,
                    id_card.wide - 36.0,
                    18.0,
                ),
                Ink::Muted,
                surface.text("settings.account_email"),
                12.5,
                500,
            ));
            scene.add(Part::words(
                Rect::new(
                    id_card.x + 18.0,
                    id_card.y + 38.0,
                    id_card.wide - 36.0,
                    24.0,
                ),
                Ink::Text,
                email,
                16.0,
                600,
            ));
            y += id_card.high + 18.0;

            // Quick links (matching Netflix Overview quick links).
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 58.0),
                &surface.text("settings.playback"),
                Some(&surface.text("settings.languages")),
                Ink::Text,
                Ask::Local(LocalMove::SettingsTab(SettingsTab::Playback)),
            );
            y += 66.0;
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 58.0),
                &surface.text("settings.devices"),
                Some(&surface.text("settings.pair_tv")),
                Ink::Text,
                Ask::Local(LocalMove::SettingsTab(SettingsTab::Devices)),
            );
            y += 66.0;
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 58.0),
                &surface.text("menu.switch"),
                None,
                Ink::Text,
                Ask::Go(address::PROFILES.to_owned()),
            );
            y += 66.0;
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 58.0),
                &surface.text("downloads.title"),
                None,
                Ink::Text,
                Ask::Local(LocalMove::OpenDownloads),
            );
            y += 66.0;
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 58.0),
                &surface.text("menu.help"),
                Some(&surface.text("help.centre.hint")),
                Ink::Text,
                Ask::Go(address::HELP.to_owned()),
            );
            y += 66.0;
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 58.0),
                &surface.text("settings.delete_account"),
                None,
                Ink::Join,
                Ask::Local(LocalMove::SettingsTab(SettingsTab::Security)),
            );
        }
        SettingsTab::Playback => {
            scene.add(
                Part::words(
                    Rect::new(content_x, y, content_w, head_high),
                    Ink::Text,
                    surface.text("settings.title"),
                    head_size.max(26.0),
                    700,
                )
                .displayed(),
            );
            y += head_high + 16.0;

            scene.add(Part::words(
                Rect::new(content_x, y, content_w, 22.0),
                Ink::Muted,
                surface.text("settings.languages"),
                14.0,
                500,
            ));
            y += 30.0;

            let langs = [
                ("en", "English"),
                ("ar", "العربية"),
                ("es", "Español"),
                ("fr", "Français"),
            ];
            let count = langs.len() as f64;
            let each = ((content_w - (count - 1.0) * sizes::GUTTER) / count).max(52.0);
            for (idx, (code, name)) in langs.into_iter().enumerate() {
                let active = surface.lang() == code;
                let rect = Rect::new(
                    content_x + (idx as f64) * (each + sizes::GUTTER),
                    y,
                    each,
                    42.0,
                );
                scene.add(
                    Part::plate(
                        rect,
                        if active { Ink::Accent } else { Ink::Surface },
                        Corner::Field,
                    )
                    .border(Ink::Text, if active { 0.0 } else { 0.12 }, 1.0)
                    .touched(Touch::Does(Ask::Local(LocalMove::Speak(code.to_owned()))))
                    .saying(name),
                );
                scene.add(
                    Part::words(
                        rect,
                        if active { Ink::AccentText } else { Ink::Text },
                        name,
                        14.0,
                        if active { 600 } else { 400 },
                    )
                    .middle(),
                );
            }
            y += 60.0;

            let next_label = format!(
                "{}: {}",
                surface.text("settings.autoplay_next"),
                surface.text(if surface.autoplay_next {
                    "settings.on"
                } else {
                    "settings.off"
                })
            );
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 54.0),
                &next_label,
                None,
                Ink::Text,
                Ask::Local(LocalMove::ToggleAutoplayNext),
            );
            y += 62.0;

            let prev_label = format!(
                "{}: {}",
                surface.text("settings.autoplay_previews"),
                surface.text(if surface.autoplay_previews {
                    "settings.on"
                } else {
                    "settings.off"
                })
            );
            action_row(
                scene,
                Rect::new(content_x, y, content_w, 54.0),
                &prev_label,
                None,
                Ink::Text,
                Ask::Local(LocalMove::ToggleAutoplayPreviews),
            );
            y += 66.0;

            if surface.signed_in() {
                if surface.confirm_action == Some(ConfirmAction::ClearHistory) {
                    confirm_card(
                        surface,
                        scene,
                        content_x,
                        content_w,
                        &mut y,
                        "settings.clear_history.ask",
                        false,
                    );
                } else {
                    action_row(
                        scene,
                        Rect::new(content_x, y, content_w, 54.0),
                        &surface.text("settings.clear_history"),
                        None,
                        Ink::Text,
                        Ask::Local(LocalMove::AskConfirm(ConfirmAction::ClearHistory)),
                    );
                    y += 62.0;
                }
            }

            if !adult_member {
                action_row(
                    scene,
                    Rect::new(content_x, y, content_w, 54.0),
                    &surface.text("menu.help"),
                    None,
                    Ink::Text,
                    Ask::Go(address::HELP.to_owned()),
                );
            }
        }
        SettingsTab::Devices => {
            scene.add(
                Part::words(
                    Rect::new(content_x, y, content_w, head_high),
                    Ink::Text,
                    surface.text("settings.devices"),
                    head_size.max(26.0),
                    700,
                )
                .displayed(),
            );
            y += head_high + 18.0;

            action_row(
                scene,
                Rect::new(content_x, y, content_w, 56.0),
                &surface.text("settings.pair_tv"),
                None,
                Ink::Text,
                Ask::Go(address::ACTIVATE.to_owned()),
            );
            y += 68.0;

            if surface.devices.is_empty() && !surface.devices_loaded {
                scene.add(Part::words(
                    Rect::new(content_x, y, content_w, 24.0),
                    Ink::Muted,
                    surface.text("say.loading"),
                    14.5,
                    400,
                ));
                y += 34.0;
            } else {
                for dev in &surface.devices {
                    let row = Rect::new(content_x, y, content_w, 58.0);
                    scene.add(Part::plate(row, Ink::Surface, Corner::Field).border(
                        Ink::Text,
                        0.08,
                        1.0,
                    ));
                    scene.add(Part::words(
                        Rect::new(
                            row.x + 16.0,
                            row.y + 18.0,
                            (row.wide - 160.0).max(60.0),
                            22.0,
                        ),
                        Ink::Text,
                        dev.name.clone(),
                        15.0,
                        500,
                    ));
                    if !dev.current {
                        let rem = Rect::new(row.right() - 122.0, row.y + 11.0, 108.0, 36.0);
                        scene.add(
                            Part::plate(rem, Ink::Raised, Corner::Button)
                                .border(Ink::Text, 0.14, 1.0)
                                .touched(Touch::Does(Ask::Local(LocalMove::AskConfirm(
                                    ConfirmAction::RemoveDevice(dev.id.clone()),
                                ))))
                                .saying(surface.text("settings.device_remove")),
                        );
                        scene.add(
                            Part::words(
                                rem,
                                Ink::Text,
                                surface.text("settings.device_remove"),
                                13.0,
                                500,
                            )
                            .middle(),
                        );
                    }
                    y += 66.0;
                }
            }

            if let Some(ConfirmAction::RemoveDevice(_)) = &surface.confirm_action {
                confirm_card(
                    surface,
                    scene,
                    content_x,
                    content_w,
                    &mut y,
                    "settings.device_remove.ask",
                    true,
                );
            } else if surface.confirm_action == Some(ConfirmAction::RemoveOtherDevices) {
                confirm_card(
                    surface,
                    scene,
                    content_x,
                    content_w,
                    &mut y,
                    "settings.devices_sign_out_others.ask",
                    true,
                );
            } else if surface.devices.iter().any(|d| !d.current) {
                action_row(
                    scene,
                    Rect::new(content_x, y, content_w, 54.0),
                    &surface.text("settings.devices_sign_out_others"),
                    None,
                    Ink::Join,
                    Ask::Local(LocalMove::AskConfirm(ConfirmAction::RemoveOtherDevices)),
                );
            }
        }
        SettingsTab::Security => {
            scene.add(
                Part::words(
                    Rect::new(content_x, y, content_w, head_high),
                    Ink::Text,
                    surface.text("settings.account"),
                    head_size.max(26.0),
                    700,
                )
                .displayed(),
            );
            y += head_high + 18.0;

            if let Some(email) = surface.session.as_ref().and_then(|s| s.email.as_deref()) {
                let email_card = Rect::new(content_x, y, content_w, 72.0);
                scene.add(Part::plate(email_card, Ink::Surface, Corner::Card).border(
                    Ink::Text,
                    0.08,
                    1.0,
                ));
                scene.add(Part::words(
                    Rect::new(
                        email_card.x + 16.0,
                        email_card.y + 12.0,
                        email_card.wide - 32.0,
                        18.0,
                    ),
                    Ink::Muted,
                    surface.text("settings.account_email"),
                    12.5,
                    500,
                ));
                scene.add(Part::words(
                    Rect::new(
                        email_card.x + 16.0,
                        email_card.y + 34.0,
                        email_card.wide - 32.0,
                        22.0,
                    ),
                    Ink::Text,
                    email,
                    15.5,
                    600,
                ));
                y += 88.0;
            }

            // App version metadata card (`help.app_version`).
            let ver_card = Rect::new(content_x, y, content_w, 72.0);
            scene.add(Part::plate(ver_card, Ink::Surface, Corner::Card).border(
                Ink::Text,
                0.08,
                1.0,
            ));
            scene.add(Part::words(
                Rect::new(
                    ver_card.x + 16.0,
                    ver_card.y + 12.0,
                    ver_card.wide - 32.0,
                    18.0,
                ),
                Ink::Muted,
                surface.text("help.app_version"),
                12.5,
                500,
            ));
            scene.add(Part::words(
                Rect::new(
                    ver_card.x + 16.0,
                    ver_card.y + 34.0,
                    ver_card.wide - 32.0,
                    22.0,
                ),
                Ink::Text,
                env!("CARGO_PKG_VERSION"),
                15.0,
                500,
            ));
            y += 88.0;

            if surface.confirm_action == Some(ConfirmAction::SignOutEverywhere) {
                confirm_card(
                    surface,
                    scene,
                    content_x,
                    content_w,
                    &mut y,
                    "settings.sign_out_everywhere.ask",
                    true,
                );
            } else {
                action_row(
                    scene,
                    Rect::new(content_x, y, content_w, 56.0),
                    &surface.text("settings.sign_out_everywhere"),
                    None,
                    Ink::Text,
                    Ask::Local(LocalMove::AskConfirm(ConfirmAction::SignOutEverywhere)),
                );
                y += 66.0;
            }

            // Account deletion (`DELETE /v1/account`) with inline confirmation + step-up support.
            if surface.confirm_action == Some(ConfirmAction::DeleteAccount) {
                confirm_card(
                    surface,
                    scene,
                    content_x,
                    content_w,
                    &mut y,
                    "settings.delete_account.ask",
                    true,
                );
            } else {
                let del_rect = Rect::new(content_x, y, content_w, 54.0);
                scene.add(
                    Part::plate(del_rect, Ink::Join, Corner::Field)
                        .opacity(0.18)
                        .border(Ink::Join, 0.65, 1.2)
                        .touched(Touch::Does(Ask::Local(LocalMove::AskConfirm(
                            ConfirmAction::DeleteAccount,
                        ))))
                        .saying(surface.text("settings.delete_account")),
                );
                scene.add(Part::words(
                    Rect::new(
                        del_rect.x + 16.0,
                        del_rect.y + 16.0,
                        del_rect.wide - 32.0,
                        22.0,
                    ),
                    Ink::Join,
                    surface.text("settings.delete_account"),
                    15.5,
                    600,
                ));
                y += 66.0;
            }

            // Direct sign-out button on this device.
            let out_rect = Rect::new(content_x, y, 180.0_f64.min(content_w), 42.0);
            scene.add(
                Part::plate(out_rect, Ink::Raised, Corner::Button)
                    .border(Ink::Text, 0.14, 1.0)
                    .touched(Touch::Does(Ask::Act(Action::SignOut { everywhere: false })))
                    .saying(surface.text("menu.sign_out")),
            );
            scene.add(
                Part::words(
                    out_rect,
                    Ink::Text,
                    surface.text("menu.sign_out"),
                    14.5,
                    500,
                )
                .middle(),
            );
        }
    }

    if adult_member && surface.step_up_open {
        step_up_modal(surface, scene);
    }
}

#[cfg(test)]
mod tests {
    use contract::account::ProfileList;
    use contract::core_msg::{
        Action, HttpMethod, RouteTarget, SessionState, SessionView, Target, View,
    };
    use contract::error::ErrorBody;
    use contract::screen::ScreenName;

    use super::super::reading::{english, on_the_wire};
    use super::super::scene::Field;
    use super::super::tests::a_profile;
    use super::super::{Ask, Surface, Window};
    use crate::host::{Reply, Turn};

    fn settings_surface(kids: bool) -> Surface {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Settings),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some(if kids { "p-Bo" } else { "p-Ada" }.to_owned()),
                scope: Some(if kids { "u-1/p-Bo" } else { "u-1/p-Ada" }.to_owned()),
                ended: None,
            }),
            profiles: Some(ProfileList {
                profiles: vec![a_profile("Ada", false, false), a_profile("Bo", true, false)],
            }),
            ..View::default()
        });
        let _ = surface.apply(&turn);
        surface
    }

    #[test]
    fn account_deletion_handles_confirmation_step_up_and_final_sign_out() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = settings_surface(false);

        // Open Security tab from sidebar, click Delete account, confirm.
        let _ = surface.press(window, &book["settings.account"]);
        assert!(surface.draw(window).says(&book["settings.delete_account"]));
        let _ = surface.press(window, &book["settings.delete_account"]);
        assert!(
            surface
                .draw(window)
                .says(&book["settings.delete_account.ask"])
        );

        let del_asks = surface.press(window, &book["common.done"]);
        assert_eq!(del_asks.len(), 1);
        assert!(matches!(
            &del_asks[0],
            Ask::Request {
                method: HttpMethod::Delete,
                path,
                ..
            } if path == "/v1/account"
        ));

        // Server demands step-up (403 StepUpRequired).
        let mut step_up_reply = Turn::default();
        step_up_reply.replies.push(Reply {
            request: "surface.account.delete".to_owned(),
            status: 403,
            elapsed_ms: 5,
            body: on_the_wire::<ErrorBody>(
                r#"{"code":"step_up_required","label":"settings.confirm_identity","build":"test"}"#,
            ),
        });
        let _ = surface.apply(&step_up_reply);
        let scene = surface.draw(window);
        assert!(scene.says(&book["settings.confirm_identity"]));

        // Secret password is never rendered into the scene.
        let pw = "correct-horse-battery";
        surface.write(Field::StepUpPassword, pw);
        let masked = surface.draw(window);
        assert!(!masked.says(pw));
        assert!(masked.says(&"\u{2022}".repeat(pw.chars().count())));

        // Submitting step-up calls POST /v1/auth/confirm and clears password immediately.
        let confirm_asks = surface.press(window, &book["common.done"]);
        assert!(matches!(
            confirm_asks.first(),
            Some(Ask::Request {
                method: HttpMethod::Post,
                path,
                ..
            }) if path == "/v1/auth/confirm"
        ));
        assert_eq!(surface.text_in(Field::StepUpPassword), "");

        // Confirmation succeeds -> automatically retries DELETE /v1/account.
        let mut confirm_ok = Turn::default();
        confirm_ok.replies.push(Reply {
            request: "surface.stepup.confirm".to_owned(),
            status: 200,
            elapsed_ms: 5,
            body: Vec::new(),
        });
        let retry_asks = surface.apply(&confirm_ok);
        assert!(
            retry_asks.iter().any(|a| matches!(
                a,
                Ask::Request {
                    method: HttpMethod::Delete,
                    path,
                    ..
                } if path == "/v1/account"
            )),
            "after step-up 200, DELETE /v1/account must retry automatically: {retry_asks:?}"
        );

        // Final DELETE /v1/account 200 -> signs out everywhere.
        let mut deleted = Turn::default();
        deleted.replies.push(Reply {
            request: "surface.account.delete".to_owned(),
            status: 200,
            elapsed_ms: 5,
            body: Vec::new(),
        });
        let final_asks = surface.apply(&deleted);
        assert_eq!(
            final_asks,
            vec![Ask::Act(Action::SignOut { everywhere: true })]
        );
    }

    #[test]
    fn cold_start_without_profiles_and_gate_switch_stay_fail_closed() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        // Cold start: signed in with a profile id, but /v1/profiles has not arrived yet.
        let mut cold = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Settings),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-Bo".to_owned()),
                scope: Some("u-1/p-Bo".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = cold.apply(&turn);
        let scene = cold.draw(window);
        assert!(!scene.says(&book["settings.delete_account"]));
        assert!(!scene.says(&book["settings.devices"]));

        // Adult opens step-up modal, then idle gate switches to Kids: modal and secrets clear.
        let mut adult = settings_surface(false);
        let _ = adult.press(window, &book["settings.account"]);
        let _ = adult.press(window, &book["settings.delete_account"]);
        let _ = adult.press(window, &book["common.done"]);
        let mut step_up = Turn::default();
        step_up.replies.push(Reply {
            request: "surface.account.delete".to_owned(),
            status: 403,
            elapsed_ms: 5,
            body: on_the_wire::<ErrorBody>(
                r#"{"code":"step_up_required","label":"settings.confirm_identity","build":"test"}"#,
            ),
        });
        let _ = adult.apply(&step_up);
        adult.write(Field::StepUpPassword, "top-secret");
        let mut gate_turn = Turn::default();
        gate_turn.views.push(View {
            gate: Some(contract::core_msg::GateView { ask: true }),
            ..View::default()
        });
        let _ = adult.apply(&gate_turn);
        assert_eq!(adult.text_in(Field::StepUpPassword), "");
        let mut kids_turn = Turn::default();
        kids_turn.views.push(View {
            gate: Some(contract::core_msg::GateView { ask: false }),
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-Bo".to_owned()),
                scope: Some("u-1/p-Bo".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = adult.apply(&kids_turn);
        let after = adult.draw(window);
        assert!(!after.says(&book["settings.confirm_identity"]));
        assert!(!after.says(&book["settings.delete_account"]));
    }

    #[test]
    fn kids_profile_never_sees_account_devices_or_delete_account() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let surface = settings_surface(true);
        let scene = surface.draw(window);
        assert!(scene.says(&book["settings.title"]));
        assert!(!scene.says(&book["settings.delete_account"]));
        assert!(!scene.says(&book["settings.devices"]));
        assert!(!scene.says(&book["settings.pair_tv"]));
        assert!(!scene.says(&book["settings.sign_out_everywhere"]));
        assert!(scene.outside().is_empty());
    }

    #[test]
    fn every_label_settings_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "common.cancel",
            "common.done",
            "downloads.title",
            "error.code",
            "error.sign_in",
            "help.app_version",
            "help.centre.hint",
            "menu.help",
            "menu.sign_out",
            "menu.switch",
            "nav.home",
            "say.loading",
            "settings.account",
            "settings.title",
            "settings.account_email",
            "settings.autoplay_next",
            "settings.autoplay_previews",
            "settings.clear_history",
            "settings.clear_history.ask",
            "settings.confirm_identity",
            "settings.delete_account",
            "settings.delete_account.ask",
            "settings.device_remove",
            "settings.device_remove.ask",
            "settings.devices",
            "settings.devices_sign_out_others",
            "settings.devices_sign_out_others.ask",
            "settings.languages",
            "settings.off",
            "settings.on",
            "settings.pair_tv",
            "settings.playback",
            "settings.sign_out_everywhere",
            "settings.sign_out_everywhere.ask",
            "settings.title",
            "signin.code",
            "signin.code.send",
            "signin.password",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }
}
