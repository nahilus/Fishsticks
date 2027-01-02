//! The sound in a room on a finer grid, on the graphics card. It follows the
//! same recipe as the processor's grid: from silence, each change at its step.
//! Only the picture uses it. The laws and the numbers come from the processor.

use eframe::egui;
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use fs_compute::{MOST_STEPS, Sound};
use fs_render::{Field, Look, Renderer};
use fs_waves::Room;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Times finer than the processor's grid, in each direction and in time.
pub const FINER: u32 = 4;
/// Submissions in a frame, so that catching up after a rewind stays smooth.
const BATCHES: usize = 3;

/// What the room was from each step on.
pub type Recipe = Vec<(u64, Arc<Room>)>;

/// Asks for the picture of one moment.
pub struct Picture {
    pub recipe: Recipe,
    /// Of the processor's grid.
    pub step: u64,
    pub cells: u32,
    pub look: Look,
    /// Pascals that have most of their colour.
    pub full: f64,
    /// Draw it, or only find out whether it can be done.
    pub wanted: bool,
    pub able: Arc<AtomicBool>,
}

struct Running {
    sound: Sound,
    field: Field,
    recipe: Recipe,
    /// The part of the recipe that its medium was last set from.
    room: Arc<Room>,
    ready: bool,
}

fn same_medium(a: &Room, b: &Room) -> bool {
    a.closed == b.closed && a.walls == b.walls && a.pockets == b.pockets
}

/// The changes made before this step.
fn before(recipe: &Recipe, step: u64) -> &[(u64, Arc<Room>)] {
    &recipe[..recipe.partition_point(|r| r.0 < step)]
}

impl CallbackTrait for Picture {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let able = fs_compute::supported(device);
        self.able.store(able, Ordering::Relaxed);
        if !able || !self.wanted {
            return vec![];
        }
        let Some(format) = resources.get::<Renderer>().map(|r| r.format) else { return vec![] };
        let first = self.recipe[0].1.clone();
        let fits = |r: &Running| r.sound.cells()[0] == self.cells * FINER && r.recipe[0].1.size == first.size;
        if !resources.get::<Running>().is_some_and(fits) {
            let sound = Sound::new(device, &first, self.cells * FINER);
            let field = Field::new(device, format, sound.rate());
            resources.insert(Running {
                sound,
                field,
                recipe: self.recipe.clone(),
                room: first.clone(),
                ready: false,
            });
        }
        let Some(run) = resources.get_mut::<Running>() else { return vec![] };
        run.follow(self, device, queue);
        let cells = run.sound.cells();
        // `rate` is −h times the pressure.
        let full = (-self.full * run.sound.step_size()) as f32;
        run.field.prepare(queue, &Look { cells, full, cell: self.look.cell / FINER as f32, ..self.look });
        vec![]
    }

    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        all: &CallbackResources,
    ) {
        // While it catches up, the processor's picture below shows.
        if self.wanted
            && let Some(run) = all.get::<Running>().filter(|r| r.ready)
        {
            run.field.paint(pass);
        }
    }
}

impl Running {
    /// Go on to the moment that is wanted, or start again if the past is another.
    fn follow(&mut self, to: &Picture, device: &wgpu::Device, queue: &wgpu::Queue) {
        let finer = u64::from(FINER);
        let (here, there) = (self.sound.step_number(), to.step * finer);
        let done = here.div_ceil(finer);
        let same = |a: &[(u64, Arc<Room>)], b: &[(u64, Arc<Room>)]| {
            a.len() == b.len()
                && a.iter().zip(b).all(|(a, b)| a.0 == b.0 && (Arc::ptr_eq(&a.1, &b.1) || a.1 == b.1))
        };
        if here > there || !same(before(&self.recipe, done), before(&to.recipe, done)) {
            let mut encoder = device.create_command_encoder(&Default::default());
            self.sound.restart(&mut encoder);
            queue.submit([encoder.finish()]);
        }
        self.recipe.clone_from(&to.recipe);
        for _ in 0..BATCHES {
            let here = self.sound.step_number();
            if here >= there {
                break;
            }
            let next = self.recipe.partition_point(|r| r.0 * finer <= here);
            let room = self.recipe[next.max(1) - 1].1.clone();
            if !same_medium(&room, &self.room) {
                self.sound.change(queue, &room);
            }
            self.room = room;
            let until = self.recipe.get(next).map_or(there, |r| there.min(r.0 * finer));
            let steps = (until - here).min(MOST_STEPS as u64) as usize;
            let mut encoder = device.create_command_encoder(&Default::default());
            self.sound.run(queue, &mut encoder, &self.room, steps);
            queue.submit([encoder.finish()]);
        }
        self.ready = self.sound.step_number() == there;
    }
}
