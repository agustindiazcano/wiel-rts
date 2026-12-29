//! Optional HD material texture pack (`assets/textures/hd_pack.wtx`).
//!
//! Off by default: the embedded bytes are parsed lazily only when the player enables
//! `TEXTURES: HD PACK` in the pause menu, passes `--hd-textures`, or runs `textures hd`
//! in the sandbox console.

use std::sync::OnceLock;

use wiel_engine::textures::TexturePack;

const HD_PACK_BYTES: &[u8] = include_bytes!("../../assets/textures/hd_pack.wtx");

/// Returns the parsed HD texture pack. Decoding of individual layers happens inside
/// `wiel_engine::Renderer::set_texture_pack` only when activated.
pub fn hd_pack() -> &'static TexturePack<'static> {
    static PACK: OnceLock<TexturePack<'static>> = OnceLock::new();
    PACK.get_or_init(|| TexturePack::parse(HD_PACK_BYTES).expect("embedded hd_pack.wtx is valid"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_hd_pack_is_valid() {
        let pack = hd_pack();
        assert_eq!(pack.layer_count(), 18);
    }
}
