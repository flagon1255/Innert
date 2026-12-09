//! The `crowd` script, for screenshots of a busy scene: things lying about all round the player
//! filling what's drawn, and a powder shell's burst going off further off, to see it's still drawn,
//! see Game::instances().

use super::*;

impl App {
    /// `--script crowd`: strews `--set crowd=400` skulls on the ground round the player, then every
    /// half a second from frame 60 sets off a shell's burst `--set crowd_blast=16` meters ahead on
    /// the ground, `--set crowd_size=2.5` meters round. What happens is printed.
    pub(super) fn crowd_step(&mut self, frame: usize) {
        let settings = settings_from_args();
        let number = |key: &str, default: f64| settings.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.parse::<f64>().ok()).unwrap_or(default);
        let vpm = self.world.voxels_per_meter as f64;
        let eye = camera_to_voxels(self.camera.position, self.world.size);
        let feet = self.player.as_ref().map_or(eye - Vector3::new(0.0, 0.0, 1.6 * vpm), |p| p.position);
        if frame == 3 {
            let n = number("crowd", 400.0) as usize;
            self.game.strew_props(feet, n, 6.0);
            println!("frame {frame}: {n} skulls strewn round the player");
        }
        if frame >= 60 && frame % 30 == 0 {
            let look = (self.camera.rotation_matrix() * Vector4::new(0.0, 1.0, 0.0, 0.0)).xyz();
            let flat = Vector3::new(look.x, look.y, 0.0).try_normalize(1e-6).unwrap_or(Vector3::x());
            let at = feet + flat * number("crowd_blast", 16.0) * vpm + Vector3::new(0.0, 0.0, 0.6 * vpm);
            self.game.burst_for_show(at, number("crowd_size", 2.5));
            let drawn = self.game.instances(&self.world, &self.view()).len();
            println!("frame {frame}: a burst {:.0} m off, {drawn} things drawn", (at - eye).norm() / vpm);
        }
    }
}
