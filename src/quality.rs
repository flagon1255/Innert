//! Quality presets: Low, Medium, High and Ultra. The first time the game starts one's picked to suit
//! the graphics card, Low for one like a GTX 960, and after that the one chosen in the settings is
//! kept from one run to the next, in %LOCALAPPDATA%\Innert\quality.txt. `--set quality=low` and so on
//! tries one out for a run without keeping it.

use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::shafts;

/// The preset that suits the graphics card, once it's been picked, see set_card()
static CARD: (Mutex<Option<Preset>>, Condvar) = (Mutex::new(None), Condvar::new());

/// Says which preset suits the graphics card picked, see suited()
pub fn set_card(preset: Preset) {
    let (card, picked) = &CARD;
    *card.lock().unwrap_or_else(|e| e.into_inner()) = Some(preset);
    picked.notify_all();
}

/// The preset to play with: `--set quality=low` and so on if given, else the one chosen in an
/// earlier run, else the one that suits the graphics card, waiting for it to be picked, as the
/// world's started on another thread meanwhile. Screenshot runs go by the card alone, so they come
/// out the same whatever was chosen.
pub fn chosen() -> Preset {
    let args: Vec<String> = std::env::args().collect();
    let asked = args.windows(2).filter(|w| w[0] == "--set").filter_map(|w| w[1].strip_prefix("quality=")).last().and_then(Preset::parse);
    if let Some(preset) = asked {
        return preset;
    }
    if !args.iter().any(|a| a == "--screenshot")
        && let Some(preset) = kept()
    {
        return preset;
    }
    let (card, picked) = &CARD;
    let guard = card.lock().unwrap_or_else(|e| e.into_inner());
    let (guard, _) = picked.wait_timeout_while(guard, Duration::from_secs(20), |c| c.is_none()).unwrap_or_else(|e| e.into_inner());
    guard.unwrap_or(Preset::High)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Low,
    Medium,
    High,
    Ultra,
}

/// What a preset sets
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Of the window's resolution, moving or still
    pub render_scale: f32,
    pub shadows: bool,
    pub ambient_occlusion: bool,
    pub bounce_light: bool,
    pub smooth_shading: bool,
    /// Leaves and grass leaning in the wind, see sway() in shaders\traverse.comp: gently, a patch
    /// at a time as slow gusts roll by, and only near the camera, so it's cheap; off on Low all the
    /// same, where every tenth of a millisecond counts
    pub wind: bool,
    /// Leaves drifting down from the trees round the camera, see leaves.rs: on in every preset, as
    /// they cost next to nothing, a few dozen single voxels
    pub falling_leaves: bool,
    pub denoise: bool,
    pub bloom: f32,
    /// How the sun shafts in the haze are drawn, see shafts.rs
    pub sun_shafts: shafts::Quality,
    /// How far off things fade into the sky, as a part of as far as the world reaches
    pub view_distance: f32,
    /// Whether water and metal mirror the world around them, rather than just the sky
    pub reflections: bool,
    /// The cheaper way of building the shown image from the rendered one, see shaders\upscale.comp
    pub fast_upscale: bool,
    /// How much the shown image is sharpened once it's built from the rendered one, 0 to 1, see
    /// sharpen() in shaders\upscale.comp: a second pass over the window's pixels, about a fifth of a
    /// millisecond at 1080p on a 4050 laptop, so only on High and Ultra, where the block edges
    /// softened by rendering at under half the window's resolution show most
    pub sharpness: f32,
    /// How far across, in meters, the water flows around the camera; further off it keeps still
    /// till the camera comes near
    pub flowing_water_m: f32,
    /// How wide the piece of the landscape kept around the player is wanted, in meters, which
    /// memory.rs narrows if the card hasn't room for it; one sees about half of it
    pub world_width_m: u32,
    /// How many voxels to a meter the world's built with. Fewer would take a quarter of the memory
    /// and be quicker to draw, but blockier, see the screenshots of Low at 8 a meter.
    pub voxels_per_meter: u32,
    /// How near, in meters, townsfolk, merchants, monsters and animals are posed afresh every frame
    /// from their pieces, moving smoothly, rather than drawn in their baked frames, see src\baked.rs:
    /// about a twentieth more of tracing a busy town square's rays at 40 meters
    pub live_npcs: u32,
    /// Rock, leaves and ground near the camera split into 4x4x4 sub-voxels, 64 to a meter, made up
    /// from the voxels as rays come to them, see detailHit() in shaders\traverse.comp. On in High and
    /// Ultra; off in Medium, where it's still a millisecond or two on a 4050 laptop where rock or
    /// leaves fill the view, `--set fine_detail=on` or the settings to have it; never anything on Low.
    pub fine_detail: bool,
    /// Out to how far, in meters, voxels are split four ways each way, then two ways
    pub detail_m: [f32; 2],
    /// The sides of steps of ground a voxel high lit as their tops, so slopes aren't banded light and
    /// dark, see shadeSurface() in shaders\traverse.comp: a lookup or two a pixel, cheap enough for
    /// Low, so on in every preset; `--set smooth_ground=off` without it
    pub smooth_ground: bool,
    /// Natural ground and rock lit as smooth land: normals and shade in hollows from the 4x4x4
    /// voxels round each corner of a face, kept with its light, so the light runs on from face to
    /// face and the grid doesn't show, see terrainCorners() in shaders\traverse.comp. A few tenths
    /// of a millisecond on a 4050 laptop on Medium, too much for a GTX 960, so on in all but Low;
    /// `--set smooth_shading=off` without it.
    pub smooth_terrain: bool,
}

/// Whether a setting's value says on, as `--set fine_detail=on` does
pub fn said_on(value: &str) -> bool {
    matches!(value.trim(), "on" | "1" | "true")
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Low, Preset::Medium, Preset::High, Preset::Ultra];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Low => "Low",
            Preset::Medium => "Medium",
            Preset::High => "High",
            Preset::Ultra => "Ultra",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Preset::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(text.trim()))
    }

    pub fn settings(self) -> Settings {
        // High is how the game has always looked. Low is for 60 frames a second at 1080p on a
        // GTX 960, a quarter as fast as an RTX 4050 laptop's.
        let high = Settings {
            // Half the window's resolution each way, sharpened after, so the edges of the voxels stay
            // crisp: a millisecond more than the 0.45 it was on a 4050 laptop at 1080p
            render_scale: 0.5,
            shadows: true,
            ambient_occlusion: true,
            bounce_light: true,
            smooth_shading: true,
            wind: true,
            falling_leaves: true,
            denoise: true,
            bloom: 0.3,
            sun_shafts: shafts::Quality::High,
            view_distance: 1.0,
            reflections: true,
            fast_upscale: false,
            sharpness: 0.8,
            flowing_water_m: 64.0,
            world_width_m: 224,
            voxels_per_meter: 16,
            live_npcs: crate::baked::LIVE_RANGE,
            fine_detail: true,
            // A sub-voxel's about a pixel across at 10 m at High's render scale, half of one at 20 m
            detail_m: [14.0, 24.0],
            smooth_ground: true,
            smooth_terrain: true,
        };
        match self {
            Preset::Low => Settings {
                render_scale: 0.33,
                wind: false,
                // Made from a sixteenth of the rendered pixels, a few hundredths of a millisecond
                bloom: 0.2,
                // The sky smeared towards the sun, a tenth of a millisecond on a 4050 laptop
                sun_shafts: shafts::Quality::Low,
                // Nearer than this the mountains fade away, which shows more than it saves
                view_distance: 1.0,
                reflections: false,
                fast_upscale: true,
                sharpness: 0.0,
                flowing_water_m: 32.0,
                // Only those near enough for their stepping to show
                live_npcs: 18,
                fine_detail: false,
                detail_m: [0.0, 0.0],
                // Half a millisecond on a 4050 laptop at the start, about two on a GTX 960
                smooth_terrain: false,
                ..high
            },
            Preset::Medium => Settings {
                render_scale: 0.4,
                sun_shafts: shafts::Quality::Low,
                fast_upscale: true,
                sharpness: 0.0,
                flowing_water_m: 48.0,
                live_npcs: 28,
                fine_detail: false,
                detail_m: [10.0, 16.0],
                ..high
            },
            Preset::High => high,
            // At the window's own resolution, for cards a few times faster than a 4050 laptop's,
            // sharpened less, as nothing's softened by being stretched
            Preset::Ultra => Settings { render_scale: 1.0, sharpness: 0.5, ..high },
        }
    }
}

/// The preset that suits a graphics card, from what it's called, whose it is and how much memory it
/// has of its own: `vendor` is its PCI vendor id, `discrete` whether it's a card of its own rather
/// than part of the processor
pub fn suited(name: &str, vendor: u32, discrete: bool, memory: u64) -> Preset {
    const NVIDIA: u32 = 0x10de;
    const AMD: u32 = 0x1002;
    const INTEL: u32 = 0x8086;
    let name = name.to_ascii_lowercase();
    // The first number in the name past a word like "rtx", so "geforce rtx 4050 laptop gpu" is 4050
    let model = |after: &str| -> Option<u32> {
        let at = name.find(after)? + after.len();
        let digits: String = name[at..].trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    };
    let by_name = if !discrete {
        Preset::Low
    } else if vendor == NVIDIA {
        if let Some(n) = model("rtx") {
            // The series and how far up it the card is: 4050 is series 40, tier 50
            let tier = n % 100;
            match tier {
                // An RTX 2050 is a laptop's, about as fast as a GTX 1650
                0..=49 => Preset::Medium,
                50 if n / 100 == 20 => Preset::Medium,
                50..=69 => Preset::High,
                _ if tier >= 80 || (tier >= 70 && name.contains(" ti")) => Preset::Ultra,
                _ => Preset::High,
            }
        } else if let Some(n) = model("gtx") {
            // A GTX 1060 or 1660 and up manages more than Low
            if n >= 1060 { Preset::Medium } else { Preset::Low }
        } else {
            Preset::Low
        }
    } else if vendor == AMD {
        if let Some(n) = model("rx") {
            match n {
                // RX 460 to 590
                0..=599 => Preset::Low,
                // RX 5500 to 5700, 6400 to 6600, 7600
                5000..=5599 | 6000..=6599 => Preset::Medium,
                6600..=6799 | 5600..=5999 | 7000..=7699 => Preset::High,
                _ => Preset::Ultra,
            }
        } else if name.contains("vega") || name.contains("radeon vii") {
            // RX Vega 56 and 64 and the Radeon VII, about a GTX 1070 to 1080
            Preset::Medium
        } else {
            Preset::Low
        }
    } else if vendor == INTEL && name.contains("arc") {
        // Arc A310 to A770 and B570 and B580, by the letter and number past "Arc(TM)"
        let model = name.split(|c: char| !c.is_ascii_alphanumeric()).find_map(|word| {
            let digits = word.strip_prefix('a').or_else(|| word.strip_prefix('b'))?;
            digits.get(..3).filter(|d| d.chars().all(|c| c.is_ascii_digit())).and_then(|d| d.parse::<u32>().ok())
        });
        match model {
            // A310 to A370M, about a GTX 1050
            Some(0..=379) => Preset::Low,
            // A380, about a GTX 1650
            Some(380..=499) => Preset::Medium,
            // A580 to A770 and the B-series, about an RTX 3060 to 4060
            Some(_) => Preset::High,
            None => Preset::Medium,
        }
    } else {
        Preset::Low
    };
    // Whatever it's called, the bigger presets need the memory for them
    let gb = memory as f64 / (1u64 << 30) as f64;
    let by_memory = if gb < 3.5 {
        Preset::Low
    } else if gb < 5.5 {
        Preset::Medium
    } else if gb < 9.5 {
        Preset::High
    } else {
        Preset::Ultra
    };
    let rank = |p: Preset| Preset::ALL.iter().position(|&q| q == p).unwrap();
    if rank(by_memory) < rank(by_name) { by_memory } else { by_name }
}

fn kept_file() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Innert").join("quality.txt")
}

/// The preset chosen in an earlier run, if one was
pub fn kept() -> Option<Preset> {
    Preset::parse(&std::fs::read_to_string(kept_file()).ok()?)
}

/// Keeps `preset` for the next run
pub fn keep(preset: Preset) {
    let file = kept_file();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, preset.name());
}

fn leaves_file() -> PathBuf {
    kept_file().with_file_name("leaves.txt")
}

/// Whether the falling leaves were turned on or off in the settings in an earlier run, kept in
/// %LOCALAPPDATA%\Innert\leaves.txt: None if they never were, so they're as the preset has them,
/// on. Screenshot runs go by the preset alone.
pub fn kept_leaves() -> Option<bool> {
    if std::env::args().any(|a| a == "--screenshot") {
        return None;
    }
    leaves_said(&std::fs::read_to_string(leaves_file()).ok()?)
}

fn leaves_said(text: &str) -> Option<bool> {
    match text.trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// Keeps the falling leaves turned on or off for the next run, as they've just been in the settings
pub fn keep_leaves(on: bool) {
    let file = leaves_file();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, if on { "on" } else { "off" });
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    /// Leaves fall in every preset, the low ones too, unless they've been turned off in the
    /// settings: and a settings folder with nothing in it says nothing either way
    #[test]
    fn leaves_fall_by_default() {
        for p in Preset::ALL {
            assert!(p.settings().falling_leaves, "{}", p.name());
        }
        assert_eq!(leaves_said(""), None);
        assert_eq!(leaves_said("off\r\n"), Some(false));
        assert_eq!(leaves_said("on"), Some(true));
        assert_eq!(leaves_file().file_name().unwrap(), "leaves.txt");
        assert_eq!(leaves_file().parent(), kept_file().parent());
    }

    #[test]
    fn cards_get_the_presets_that_suit_them() {
        assert_eq!(suited("NVIDIA GeForce GTX 960", 0x10de, true, 2 * GB), Preset::Low);
        assert_eq!(suited("NVIDIA GeForce GTX 960", 0x10de, true, 4 * GB), Preset::Low);
        assert_eq!(suited("NVIDIA GeForce GTX 1060 6GB", 0x10de, true, 6 * GB), Preset::Medium);
        assert_eq!(suited("NVIDIA GeForce RTX 4050 Laptop GPU", 0x10de, true, 6 * GB), Preset::High);
        assert_eq!(suited("NVIDIA GeForce RTX 3050", 0x10de, true, 8 * GB), Preset::High);
        assert_eq!(suited("NVIDIA GeForce RTX 4090", 0x10de, true, 24 * GB), Preset::Ultra);
        assert_eq!(suited("NVIDIA GeForce RTX 4070 Ti SUPER", 0x10de, true, 16 * GB), Preset::Ultra);
        assert_eq!(suited("AMD Radeon RX 470", 0x1002, true, 4 * GB), Preset::Low);
        assert_eq!(suited("AMD Radeon RX 6600", 0x1002, true, 8 * GB), Preset::High);
        assert_eq!(suited("Intel(R) Iris(R) Xe Graphics", 0x8086, false, 2 * GB), Preset::Low);
        assert_eq!(suited("Intel(R) Arc(TM) A770 Graphics", 0x8086, true, 16 * GB), Preset::High);
        // AMD's and Intel's of a GTX 960's age and up, as their drivers name them under Windows
        assert_eq!(suited("Radeon RX 570 Series", 0x1002, true, 4 * GB), Preset::Low);
        assert_eq!(suited("AMD Radeon RX 580 2048SP", 0x1002, true, 8 * GB), Preset::Low);
        assert_eq!(suited("Radeon RX Vega", 0x1002, true, 8 * GB), Preset::Medium);
        assert_eq!(suited("AMD Radeon RX 5700 XT", 0x1002, true, 8 * GB), Preset::High);
        assert_eq!(suited("AMD Radeon RX 6500 XT", 0x1002, true, 4 * GB), Preset::Medium);
        assert_eq!(suited("AMD Radeon RX 7900 XTX", 0x1002, true, 24 * GB), Preset::Ultra);
        assert_eq!(suited("AMD Radeon(TM) Graphics", 0x1002, false, 512 << 20), Preset::Low);
        assert_eq!(suited("AMD Radeon 780M Graphics", 0x1002, false, 2 * GB), Preset::Low);
        assert_eq!(suited("Intel(R) UHD Graphics 620", 0x8086, false, 4 * GB), Preset::Low);
        assert_eq!(suited("Intel(R) RaptorLake-S Mobile Graphics Controller", 0x8086, false, 8 * GB), Preset::Low);
        // Meteor Lake's integrated graphics are called Arc too
        assert_eq!(suited("Intel(R) Arc(TM) Graphics", 0x8086, false, 8 * GB), Preset::Low);
        assert_eq!(suited("Intel(R) Arc(TM) A380 Graphics", 0x8086, true, 6 * GB), Preset::Medium);
        assert_eq!(suited("Intel(R) Arc(TM) A370M Graphics", 0x8086, true, 4 * GB), Preset::Low);
        assert_eq!(suited("Intel(R) Arc(TM) B580 Graphics", 0x8086, true, 12 * GB), Preset::High);
        // Only Intel's are Arc
        assert_eq!(suited("Searchlight GPU", 0x1234, true, 8 * GB), Preset::Low);
        // However fast, without the memory for more
        assert_eq!(suited("NVIDIA GeForce RTX 3080", 0x10de, true, 4 * GB), Preset::Medium);
    }

    /// Fine detail is on in High and Ultra, off in Medium and Low, and Low has no range for it at
    /// all, so even turned on it splits nothing there. Smooth steps of ground are on in every preset,
    /// smooth light on rock and ground in all but Low.
    #[test]
    fn fine_detail_on_in_high_and_smooth_land_on_by_default() {
        for p in Preset::ALL {
            assert_eq!(p.settings().fine_detail, matches!(p, Preset::High | Preset::Ultra), "{}", p.name());
            assert!(p.settings().smooth_ground, "{}", p.name());
            assert_eq!(p.settings().smooth_terrain, p != Preset::Low, "{}", p.name());
        }
        assert_eq!(Preset::Low.settings().detail_m, [0.0, 0.0]);
        for p in [Preset::Medium, Preset::High, Preset::Ultra] {
            let [full, half] = p.settings().detail_m;
            assert!(full > 0.0 && half > full && half <= 32.0, "{}", p.name());
        }
        assert!(said_on("on") && said_on("1") && said_on("true"));
        assert!(!said_on("off") && !said_on("0") && !said_on(""));
    }

    /// Sharpening's a pass of its own over the window's pixels, so Low and Medium, kept as fast as
    /// they were, go without; High and Ultra have it, Ultra less, as it's rendered at the window's
    /// resolution
    #[test]
    fn only_high_and_ultra_are_sharpened() {
        assert_eq!(Preset::Low.settings().sharpness, 0.0);
        assert_eq!(Preset::Medium.settings().sharpness, 0.0);
        let (high, ultra) = (Preset::High.settings().sharpness, Preset::Ultra.settings().sharpness);
        assert!(high > 0.0 && high <= 1.0 && ultra > 0.0 && ultra < high);
    }

    /// The gentle wind in the leaves and grass is on in all but Low
    #[test]
    fn wind_is_on_in_all_but_low() {
        for p in Preset::ALL {
            assert_eq!(p.settings().wind, p != Preset::Low, "{}", p.name());
        }
    }

    #[test]
    fn presets_read_back_by_name() {
        for p in Preset::ALL {
            assert_eq!(Preset::parse(p.name()), Some(p));
            assert_eq!(Preset::parse(&p.name().to_lowercase()), Some(p));
        }
        assert_eq!(Preset::parse("nonsense"), None);
    }

    #[test]
    fn lower_presets_draw_fewer_pixels() {
        let scales: Vec<f32> = Preset::ALL.iter().map(|p| p.settings().render_scale).collect();
        assert!(scales.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(Preset::High.settings().render_scale, 0.5);
        // Low and Medium as they were, so they're no slower
        assert_eq!(Preset::Low.settings().render_scale, 0.33);
        assert_eq!(Preset::Medium.settings().render_scale, 0.4);
    }
}
