// native_hooks::Game::native_frame (a hook point): once per frame, read the
// game into the engine and let it advance.
fn punchy_frame(game: &mut crate::game::Game<'_>, elapsed: std::time::Duration) {
    crate::game::punchy::frame(game, elapsed);
}
