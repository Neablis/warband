//! Responsive panel sizes: one place decides how much of the screen
//! the panels may take, so a laptop window keeps the fight visible.
//! Pure numbers from the window size; the windows in `panel.rs` and
//! the popups in `notice.rs` only apply them.

/// Panel sizes for one window size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelLayout {
    /// A laptop-sized window: panels start collapsed and compact.
    pub(crate) small: bool,
    pub(crate) left_width: f32,
    pub(crate) right_width: f32,
    pub(crate) examine_width: f32,
    /// No panel window grows taller than this.
    pub(crate) max_height: f32,
    /// The scrolling body inside a panel, under its header rows.
    pub(crate) scroll_height: f32,
    /// Popups over the fight: readable, never most of the screen.
    pub(crate) popup_min_width: f32,
    pub(crate) popup_max_width: f32,
    /// One bottom squad card, and the widest the card row may grow
    /// before it scrolls sideways instead of covering the fight.
    pub(crate) card_width: f32,
    pub(crate) card_height: f32,
    pub(crate) cards_max_width: f32,
}

/// Sizes for a window `width` by `height` points. Panels are capped
/// as a share of the window, not just in points: the right panel
/// once auto-sized to its widest row of toggles and covered half a
/// laptop screen (2026-12-31).
pub(crate) fn panel_layout(width: f32, height: f32) -> PanelLayout {
    let small = width < 1600.0 || height < 1000.0;
    let left_width = if small {
        216.0_f32.min(width * 0.34)
    } else {
        248.0_f32.min(width * 0.26)
    }
    .max(176.0_f32.min(width * 0.5));
    let right_width = if small {
        300.0_f32.min(width * 0.40)
    } else {
        344.0_f32.min(width * 0.28)
    }
    .max(240.0_f32.min(width * 0.6));
    let max_height = height * if small { 0.72 } else { 0.92 };
    PanelLayout {
        small,
        left_width,
        right_width,
        examine_width: 320.0_f32.min(width * 0.36).max(220.0_f32.min(width * 0.6)),
        max_height,
        scroll_height: (max_height - 110.0).max(100.0),
        popup_min_width: 320.0_f32.min(width * 0.6),
        popup_max_width: 680.0_f32.min(width * 0.72),
        // Cards stay glanceable on a laptop: four friendly squads
        // fit across half the window. Tall enough that title,
        // order, health bar and morale square each get their own
        // line without crunching (Mitchell, 2026-12-31). More
        // squads scroll, they do not shrink the words or spill
        // over the side panels.
        card_width: if small { 136.0 } else { 156.0 },
        card_height: if small { 72.0 } else { 84.0 },
        cards_max_width: (width * 0.92).min(if small { 760.0 } else { 980.0 }),
    }
}

/// Whether the scenario/tools panel is shown in full: before the
/// battle (waiting/paused, the home state) and after it, but not
/// while it runs, when it crowds the fight. `expanded` is the
/// person's mid-fight override; it is forgotten when the fight stops
/// running, so the next fight auto-hides again.
pub(crate) fn scenario_panel_shown(
    waiting: bool,
    paused: bool,
    winner: bool,
    expanded: bool,
) -> bool {
    waiting || paused || winner || expanded
}

#[cfg(test)]
mod tests {
    use super::panel_layout;

    #[test]
    fn a_laptop_window_keeps_the_fight_visible() {
        // A 14-inch laptop's logical size, the screenshot that
        // prompted this: panels capped, collapsed by default.
        let layout = panel_layout(1512.0, 982.0);
        assert!(layout.small);
        assert!(layout.left_width <= 216.0);
        assert!(layout.right_width <= 300.0);
        assert!(layout.max_height <= 982.0 * 0.72);
        assert!(layout.left_width + layout.right_width < 1512.0 * 0.4);
        assert!(layout.popup_max_width <= 680.0);
        // Four squad cards fit in half the laptop window, and the
        // card strip is shallow against its height.
        assert!(layout.card_width * 4.0 + 18.0 < 1512.0 * 0.5);
        assert!(layout.card_height < 982.0 * 0.09);
        assert!(layout.cards_max_width <= 1512.0 * 0.92);
    }

    #[test]
    fn a_small_window_caps_harder_and_a_big_one_keeps_room() {
        let tiny = panel_layout(1024.0, 700.0);
        assert!(tiny.small);
        assert!(tiny.right_width <= 1024.0 * 0.4);
        assert!(tiny.max_height <= 700.0 * 0.72);
        assert!(tiny.popup_min_width <= 1024.0 * 0.6);

        let big = panel_layout(2560.0, 1440.0);
        assert!(!big.small);
        assert_eq!(big.left_width, 248.0);
        assert_eq!(big.right_width, 344.0);
        assert!(big.max_height > 1000.0);
    }
}
