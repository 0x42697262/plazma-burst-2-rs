use crate::desktop::{SCENE_ERROR, Scene, Settings, Stage, View, overlay::label, replay::Replay};
use num_traits::ToPrimitive;
use pb2_sim::{Milliseconds, Rate};
use std::io::Read;
use tiny_skia::{FillRule, Paint, PathBuilder, Rect, Stroke, Transform};

#[derive(Default)]
pub(crate) struct DebugView {
    pub(crate) paused: bool,
    pub(crate) single: bool,
    pub(crate) replay: Option<Replay>,
    tick: usize,
    failure: Option<String>,
}

impl DebugView {
    pub(crate) fn load(settings: &Settings, stage: &mut Stage) -> Result<Option<Self>, String> {
        if !settings.debug {
            return Ok(None);
        }
        let mut debug = Self::default();
        if let Some(path) = &settings.replay {
            const MAX_BYTES: u64 = 32 * 1024 * 1024;
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes))
                .map_err(|error| error.to_string())?;
            let (replay, loaded) =
                Replay::read(&bytes, settings.profile.rate, settings.profile.physics)
                    .map_err(|error| error.to_string())?;
            *stage = loaded;
            debug.replay = Some(replay);
        }
        Ok(Some(debug))
    }

    pub(crate) fn reset(&mut self) {
        self.paused = false;
        self.tick = 0;
        self.failure = None;
        self.single = false;
    }

    pub(crate) fn update(
        &mut self,
        scene: &mut Scene,
        now: Milliseconds,
        delta: Milliseconds,
        rate: Rate,
    ) -> Result<(), String> {
        if self.paused && !self.single {
            return Ok(());
        }
        if self.failure.is_some() {
            self.paused = true;
            self.single = false;
            return Ok(());
        }
        let elapsed = if self.single {
            self.single = false;
            Milliseconds(match rate {
                Rate::Twenty => 50,
                Rate::Thirty => 33,
                Rate::Sixty => 17,
            })
        } else {
            delta
        };
        if let Some(replay) = &self.replay {
            if self.tick >= replay.count {
                self.paused = true;
                return Ok(());
            }
            if let Err(error) = replay.step(self.tick, &mut scene.player) {
                let message = format!("tick {} {error}", self.tick + 1);
                eprintln!("{message}");
                self.failure = Some(message);
                self.paused = true;
            }
            scene.view = View::new(&scene.player);
            if self.tick + 1 == replay.count && self.failure.is_none() {
                self.paused = true;
                eprintln!("Replay ended at tick {}", replay.count);
            }
        } else {
            scene.step(now, elapsed)?;
            if self.paused {
                scene.view = View::new(&scene.player);
            }
        }
        self.tick += 1;
        Ok(())
    }

    pub(crate) fn draw(&self, scene: &mut Scene) -> Result<(), String> {
        const RADIUS: f32 = 2.;
        let camera = scene
            .view
            .sample(scene.view.prior_camera, scene.view.camera);
        let shift = Transform::from_translate(
            camera.horizontal.to_f32().ok_or(SCENE_ERROR)?,
            camera.vertical.to_f32().ok_or(SCENE_ERROR)?,
        );
        let mut line = Paint::default();
        line.set_color_rgba8(0, 245, 255, 230);
        let mut outlines = PathBuilder::new();
        for wall in &scene.stage.walls {
            let rect = Rect::from_xywh(
                wall.left.to_f32().ok_or(SCENE_ERROR)?,
                wall.top.to_f32().ok_or(SCENE_ERROR)?,
                wall.width.to_f32().ok_or(SCENE_ERROR)?,
                wall.height.to_f32().ok_or(SCENE_ERROR)?,
            )
            .ok_or(SCENE_ERROR)?;
            outlines.push_rect(rect);
        }
        let atoms = scene.player.atoms();
        let point = |index: usize| -> Result<(f32, f32), String> {
            Ok((
                atoms
                    .horizontal
                    .get(index)
                    .and_then(ToPrimitive::to_f32)
                    .ok_or(SCENE_ERROR)?,
                atoms
                    .vertical
                    .get(index)
                    .and_then(ToPrimitive::to_f32)
                    .ok_or(SCENE_ERROR)?,
            ))
        };
        for (parent, child) in scene.player.links().endpoints() {
            let (left, top) = point(parent)?;
            let (right, bottom) = point(child)?;
            outlines.move_to(left, top);
            outlines.line_to(right, bottom);
        }
        scene.frame.stroke_path(
            &outlines.finish().ok_or(SCENE_ERROR)?,
            &line,
            &Stroke::default(),
            shift,
            None,
        );
        line.set_color_rgba8(255, 196, 40, 255);
        for index in 0..atoms.horizontal.len() {
            let (left, top) = point(index)?;
            let circle = PathBuilder::from_circle(left, top, RADIUS).ok_or(SCENE_ERROR)?;
            scene
                .frame
                .fill_path(&circle, &line, FillRule::Winding, shift, None);
        }
        let clock = scene.player.time();
        let state = if self.paused {
            "PAUSED"
        } else {
            "RUN"
        };
        label(
            &mut scene.frame,
            &format!(
                "{state} tick {} speed {:.5} fixed {:.5}  F5 pause  F6 step",
                self.tick,
                clock.speed(),
                clock.fixed_base()
            ),
            0,
            false,
        );
        if let Some(message) = &self.failure {
            label(&mut scene.frame, message, 12, true);
        }
        Ok(())
    }
}
