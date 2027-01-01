//! The prompts along the edge of the screen: the few things worth a reminder, as the device's own
//! glyphs. The window and the tools' captures draw the same ones.

use pav_core::arpg::GameFrame;
use pav_core::frame::HudFrame;

use crate::Device;

/// What to remind of: in a game of the hook only the menu (its own prompts are its screen's),
/// and nothing where the game has its own menu, or in a `round` on 52in1.
pub fn prompts(device: Device, game: Option<&GameFrame>, hud: &HudFrame, round: bool) -> Vec<crate::glyph::Prompt> {
    let own_menu = hud.screen.as_ref().is_some_and(|s| s.own_menu);
    match hud.play.is_some() {
        true if own_menu || round => Vec::new(),
        true => vec![menu_prompt(device)],
        false => hint_prompts(device, game, round),
    }
}

fn menu_prompt(device: Device) -> crate::glyph::Prompt {
    crate::glyph::Prompt { glyphs: crate::controls::glyphs("menu", device), label: pav_core::t!("controls.menu") }
}

/// The prompts along the bottom of the screen: the few things worth a reminder, as the device's
/// glyphs (the HUD shows the skills', the potion's and anything in reach's). Only what there is:
/// a map on a level of the descent, no way to town from a trial (nor time for the bag on its
/// stage), no menu and no way to town in a `round` on 52in1.
fn hint_prompts(device: Device, game: Option<&pav_core::arpg::GameFrame>, round: bool) -> Vec<crate::glyph::Prompt> {
    use crate::glyph::Prompt;
    let p = |action: &str, label: String| Prompt { glyphs: crate::controls::glyphs(action, device), label };
    let mut out = if round { Vec::new() } else { vec![menu_prompt(device)] };
    if let Some(g) = game {
        if g.trial.as_ref().is_some_and(|t| t.stage) {
            return out;
        }
        out.push(p(
            "inventory",
            if device == Device::Gamepad { pav_core::t!("hint.hero") } else { pav_core::t!("hint.inventory") },
        ));
        if device != Device::Gamepad {
            out.push(p("tree", pav_core::t!("hint.passives")));
            if g.trial.is_none() && !round {
                out.push(p("town", pav_core::t!("controls.town_portal")));
            }
        }
        if g.level.is_some() {
            out.push(p("map", pav_core::t!("controls.map")));
        }
    } else {
        // In the pavilion: how to get about, and its two toys. (Its panels' keys are in the
        // pause menu's Controls.)
        let mut ways = vec![
            p("move", pav_core::t!("controls.move")),
            p("jump", pav_core::t!("controls.jump")),
            p("bomb", pav_core::t!("controls.bomb")),
        ];
        ways.append(&mut out);
        out = ways;
    }
    out.retain(|p| !p.glyphs.is_empty());
    out
}

/// Prompts as the device's glyphs: along the bottom (the pavilion), or in play a column in the
/// bottom right corner, clear of the orbs, the skill bar and the experience bar.
pub fn bar(ctx: &egui::Context, prompts: &[crate::glyph::Prompt], style: crate::glyph::PadStyle, in_play: bool) {
    if prompts.is_empty() {
        return;
    }
    let screen = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hints")));
    let color = egui::Color32::from_white_alpha(215);
    if in_play {
        let h = 18.0;
        // (Over the mana orb where the window is too narrow for both side by side.)
        let up = if screen.width() < 940.0 { 142.0 } else { 14.0 };
        for (i, prompt) in prompts.iter().rev().enumerate() {
            let at = screen.right_bottom() - egui::vec2(14.0, up + i as f32 * (h + 8.0));
            crate::glyph::row(&p, at, egui::Align2::RIGHT_BOTTOM, std::slice::from_ref(prompt), h, style, color);
        }
    } else {
        crate::glyph::row(
            &p,
            screen.center_bottom() - egui::vec2(0.0, 14.0),
            egui::Align2::CENTER_BOTTOM,
            prompts,
            18.0,
            style,
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use pav_core::Sim;

    use super::*;

    /// A prompt shows only where there is what it names, on every device.
    #[test]
    fn the_prompts_name_only_what_there_is() {
        let (map, town) = (pav_core::t!("controls.map"), pav_core::t!("controls.town_portal"));
        let frame = |scene: &str| Sim::new(scene, 1).unwrap().frame().game.unwrap();
        let (level, village, stage) = (frame("level/1"), frame("town"), frame("trial/pack"));
        for device in [Device::Gamepad, Device::KeyboardMouse] {
            let shown = |g, round| hint_prompts(device, Some(g), round).into_iter().map(|p| p.label).collect::<Vec<_>>();
            assert!(shown(&level, false).contains(&map), "{device:?}");
            assert!(!shown(&village, false).contains(&map), "{device:?}");
            assert_eq!(shown(&stage, false), [pav_core::t!("controls.menu")], "{device:?}");
            assert!(shown(&stage, true).is_empty(), "{device:?}: a round has no menu");
            assert!(!shown(&level, true).contains(&town), "{device:?}: a round has no way home");
            assert!(!shown(&stage, false).contains(&town));
        }
    }
}
