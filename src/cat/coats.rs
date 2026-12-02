//! The other twelve coats, after Joeypc6's Sunny Lyrics cats (`src/game/cats.rs`, which drew
//! them from this cat): common looks, not named characters. Their colours are read off that
//! mod's pictures. A coat without stripes carries its base as its mark.
use super::*;

/// A short-haired, single-coloured coat: no stripes, no cream.
const fn plain(base: u32, shade: u32, light: u32, dark: u32, eye: u32, nose: u32) -> Coat {
    Coat {
        base: hex(base),
        shade: hex(shade),
        light: hex(light),
        mark: hex(base),
        mark_shade: hex(dark),
        cream: hex(base),
        eye: hex(eye),
        nose: hex(nose),
        inner_ear: hex(0xd98a8e),
        outline: hex(0x000000),
        points: false,
        tail_width: 1.1,
        white: None,
        patches: None,
        fluff: 0.,
    }
}

const fn outlined(coat: Coat, outline: u32) -> Coat {
    Coat {
        outline: hex(outline),
        ..coat
    }
}

pub(super) const BLACK: Coat = Coat {
    inner_ear: hex(0x4e3c46),
    ..outlined(
        plain(0x2a262e, 0x1a181c, 0x56505d, 0x130f13, 0xf2c53d, 0x46383e),
        0x0c0a0e,
    )
};

pub(super) const TUXEDO: Coat = Coat {
    cream: hex(0xf7f5f0),
    white: Some(hex(0xf7f5f0)),
    eye: hex(0xb9d24a),
    nose: hex(0xd98f94),
    ..BLACK
};

pub(super) const BRITISH: Coat = Coat {
    inner_ear: hex(0xa27f8a),
    ..outlined(
        plain(0x8d97a5, 0x6c7786, 0xb9c1cd, 0x4d5765, 0xe3872e, 0x6f5d68),
        0x252a33,
    )
};

pub(super) const WHITE: Coat = Coat {
    inner_ear: hex(0xf0a8a8),
    ..outlined(
        plain(0xf7f5f1, 0xdad4cd, 0xffffff, 0xaaa39b, 0x5cb2ff, 0xeda3a3),
        0x3a3436,
    )
};

pub(super) const SPHYNX: Coat = Coat {
    inner_ear: hex(0xdd9d93),
    tail_width: 0.9,
    ..outlined(
        plain(0xe9bba8, 0xca9583, 0xf8dcce, 0xa5725f, 0x86c66c, 0xd98a86),
        0x3e2622,
    )
};

pub(super) const CALICO: Coat = Coat {
    cream: hex(0xfbf8f1),
    patches: Some([hex(0xe08a3c), hex(0x2b2525)]),
    inner_ear: hex(0xf1a39a),
    ..outlined(
        plain(0xf6f1e8, 0xd8d1c2, 0xfffcf5, 0xa09b97, 0xd9a43a, 0xe79b98),
        0x2a2022,
    )
};

pub(super) const GINGER: Coat = Coat {
    base: hex(0xf39a34),
    shade: hex(0xc96c23),
    light: hex(0xffd496),
    mark: hex(0x7c3810),
    mark_shade: hex(0x5d280b),
    cream: hex(0xfff8ee),
    eye: hex(0x9fc23c),
    white: Some(hex(0xfff8ee)),
    ..TABBY
};

pub(super) const MAINE_COON: Coat = Coat {
    base: hex(0x8f6c4a),
    shade: hex(0x6b4e34),
    light: hex(0xc4a37d),
    mark: hex(0x3e2b1e),
    mark_shade: hex(0x2b1f13),
    cream: hex(0xe2cfae),
    eye: hex(0xc2b43a),
    nose: hex(0xb27466),
    inner_ear: hex(0xd8a49a),
    outline: hex(0x24180f),
    fluff: 1.,
    ..TABBY
};

pub(super) const NORWEGIAN: Coat = Coat {
    base: hex(0xa3a3a0),
    shade: hex(0x7d7d7b),
    light: hex(0xd6d6d3),
    mark: hex(0x4b4b4d),
    mark_shade: hex(0x3a3a3c),
    cream: hex(0xe6e3dc),
    eye: hex(0x8cc25a),
    nose: hex(0xc08a86),
    inner_ear: hex(0xe3a3a0),
    outline: hex(0x1f1f22),
    white: Some(hex(0xe6e3dc)),
    fluff: 0.9,
    ..TABBY
};

pub(super) const PERSIAN: Coat = Coat {
    cream: hex(0xf8eedc),
    inner_ear: hex(0xdb8f8a),
    fluff: 1.,
    tail_width: 1.2,
    ..outlined(
        plain(0xf2e4cc, 0xd4c3a3, 0xfffaf0, 0xa58e6d, 0xe08a2a, 0xd99a92),
        0x3a2c22,
    )
};

pub(super) const RAGDOLL: Coat = Coat {
    base: hex(0xf1e7d6),
    shade: hex(0xd7c6ac),
    light: hex(0xfff9ef),
    mark: hex(0x5b4334),
    eye: hex(0x4f9ef0),
    nose: hex(0x9a6a62),
    inner_ear: hex(0x7d564c),
    outline: hex(0x2c2020),
    white: Some(hex(0xfbf7f0)),
    fluff: 0.8,
    ..SIAMESE
};

pub(super) const SNOWSHOE: Coat = Coat {
    base: hex(0xe9dcc6),
    mark: hex(0x4a3428),
    mark_shade: hex(0x332219),
    eye: hex(0x58aef8),
    white: Some(hex(0xfaf6ee)),
    ..SIAMESE
};
