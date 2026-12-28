// native_hooks::Game::native_settings_click (a hook point): a click on one of
// Punchy!'s buttons changes and keeps that setting.
fn punchy_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::punchy::click(game, mod_id, button);
}
