//! Typefaces: Barlow for the HUD and menus, Barlow Condensed for titles. Both are by the Barlow
//! Project Authors under the SIL Open Font Licence (assets/fonts/OFL.txt). They're compiled into
//! the game and put into fixed asset slots at start-up, so any text can use them by handle.

use bevy::{asset::uuid_handle, prelude::*};

pub const BODY: Handle<Font> = uuid_handle!("6f1d0c52-3a7e-4d1b-9f60-2c8e51a7b301");
pub const BODY_REGULAR: Handle<Font> = uuid_handle!("6f1d0c52-3a7e-4d1b-9f60-2c8e51a7b302");
pub const BODY_BOLD: Handle<Font> = uuid_handle!("6f1d0c52-3a7e-4d1b-9f60-2c8e51a7b303");
pub const TITLE: Handle<Font> = uuid_handle!("6f1d0c52-3a7e-4d1b-9f60-2c8e51a7b304");
pub const TITLE_MEDIUM: Handle<Font> = uuid_handle!("6f1d0c52-3a7e-4d1b-9f60-2c8e51a7b305");

pub struct FontsPlugin;

impl Plugin for FontsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, load);
    }
}

fn load(mut fonts: ResMut<Assets<Font>>) {
    let faces: [(&Handle<Font>, &[u8]); 5] = [
        (&BODY, include_bytes!("../assets/fonts/Barlow-Medium.ttf")),
        (&BODY_REGULAR, include_bytes!("../assets/fonts/Barlow-Regular.ttf")),
        (&BODY_BOLD, include_bytes!("../assets/fonts/Barlow-SemiBold.ttf")),
        (&TITLE, include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf")),
        (&TITLE_MEDIUM, include_bytes!("../assets/fonts/BarlowCondensed-Medium.ttf")),
    ];
    for (h, bytes) in faces {
        let _ = fonts.insert(h.id(), Font::from_bytes(bytes.to_vec()));
    }
}

pub fn with(face: &Handle<Font>, size: f32) -> TextFont {
    TextFont { font: bevy::text::FontSource::Handle(face.clone()), font_size: bevy::text::FontSize::Px(size), ..default() }
}

/// Big condensed capitals for titles and place names.
pub fn title(size: f32) -> TextFont {
    with(&TITLE, size)
}

pub fn bold(size: f32) -> TextFont {
    with(&BODY_BOLD, size)
}

pub fn regular(size: f32) -> TextFont {
    with(&BODY_REGULAR, size)
}
