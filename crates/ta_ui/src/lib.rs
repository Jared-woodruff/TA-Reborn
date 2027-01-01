//! TA Reborn's visual identity, shared by the launcher and the game, after Total Annihilation's own screens: a wall of
//! near-black etched plates, screens of dark green glass in bolted steel conduits, buttons of glass between two bolted
//! ends, heavy narrow lettering in worn cream, green lamps for what is on.
//!
//! [`theme`] holds the palette, the fonts and the egui style; [`steel`] is the steelwork and [`metal`] the materials by
//! what they are for (buttons, screens, plates, lamps, embossed titles); [`screen`] the great screens a page is built
//! of; [`logo`] the game's name; [`widgets`] the custom-painted pieces (buttons, cards, switches, segmented
//! selectors...); [`panel`] the window chrome for pages and modal dialogs, with their transitions; [`title`] the title
//! menu's page;
//! [`caps`] a keyboard's keys and a controller's buttons as they look;
//! [`scroll`] scroll areas with a thumb in sight and their contents fading at a cut edge;
//! [`settings`] the settings screen the game and the launcher share; [`keys`] the game's keys
//! as they are named, and the wait for a new one; [`sound`] the
//! interface sounds widgets ask for; [`motion`] whether idle animations run or hold still;
//! [`fresh`] keeps a double click's second click from what the first brought up; [`zoom`] keeps
//! the pointer where it is as the interface's scale changes.

pub mod badges;
pub mod benchmark;
pub mod caps;
pub mod credits;
pub mod faction;
pub mod film;
pub mod fresh;
pub mod hall;
pub mod i18n;
pub mod icon;
pub mod keys;
pub mod loading;
pub mod metal;
pub mod mint;
pub mod motion;
pub mod pad;
pub mod panel;
pub mod portrait;
pub mod profiles;
pub mod progress;
pub mod logo;
pub mod raster;
pub mod record_mods;
pub mod recycle;
pub mod rows;
pub mod screen;
pub mod scroll;
pub mod seasonal;
pub mod settings;
pub mod sound;
#[cfg(test)]
mod specimen;
pub mod steel;
pub mod theme;
pub mod title;
pub mod tooltip;
pub mod widgets;
pub mod zoom;
