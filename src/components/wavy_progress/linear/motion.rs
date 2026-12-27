// Copyright 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use super::{Config, ProgressIndicatorError};
use crate::motion::MaterialEasing;

#[derive(Clone, Copy, Debug)]
pub(super) enum Mode {
    Determinate,
    Indeterminate {
        cycle: f64,
        second: bool,
    },
    Exit {
        cycle: f64,
        elapsed: f64,
        second: bool,
    },
    Enter {
        elapsed: f64,
    },
}

#[derive(Clone, Copy)]
pub(super) struct Animation {
    pub mode: Mode,
    pub progress: f32,
    pub amplitude: f32,
    pub phase: f64,
    pub handoff: f32,
    from_amplitude: f32,
    target_amplitude: f32,
    amplitude_time: f64,
    determinate_amplitude: f32,
}

impl Animation {
    pub fn new(progress: f32, amplitude: f32) -> Self {
        let unknown = !progress.is_finite();
        Self {
            mode: if unknown {
                Mode::Indeterminate {
                    cycle: 0.0,
                    second: true,
                }
            } else {
                Mode::Determinate
            },
            progress,
            amplitude,
            phase: 0.0,
            handoff: 1.0,
            from_amplitude: amplitude,
            target_amplitude: amplitude,
            amplitude_time: 0.5,
            determinate_amplitude: amplitude,
        }
    }

    pub fn indeterminate(self) -> bool {
        matches!(self.mode, Mode::Indeterminate { .. } | Mode::Exit { .. })
    }

    fn retarget(&mut self, target: f32, snap: bool) {
        if snap {
            self.amplitude = target;
            self.from_amplitude = target;
            self.amplitude_time = 0.5;
        } else if target != self.target_amplitude {
            self.from_amplitude = self.amplitude;
            self.amplitude_time = 0.0;
        }
        self.target_amplitude = target;
    }

    pub fn request(
        &mut self,
        progress: f32,
        amplitude: f32,
        indeterminate_amplitude: f32,
        reduced: bool,
    ) {
        self.progress = progress;
        if progress.is_finite() {
            self.determinate_amplitude = amplitude;
            if reduced {
                self.mode = Mode::Determinate;
                self.handoff = 1.0;
            }
        } else if !matches!(self.mode, Mode::Indeterminate { .. }) {
            // A returning indeterminate request cancels exit, preserving the
            // second line's eligibility until the next complete cycle.
            self.mode = match self.mode {
                Mode::Exit {
                    cycle,
                    elapsed,
                    second,
                } => Mode::Indeterminate {
                    cycle: exit_clock(cycle, elapsed, second) % 1.750,
                    second,
                },
                _ => Mode::Indeterminate {
                    cycle: 0.0,
                    second: true,
                },
            };
            self.handoff = 1.0;
        }
        let target = if self.indeterminate() && progress.is_finite() {
            // Exit uses the current callback with NaN, not the finite request or
            // the previous configuration's target. Enter snaps the finite target.
            indeterminate_amplitude
        } else {
            amplitude
        };
        self.retarget(target, reduced);
    }

    pub fn amplitude_running(self) -> bool {
        self.amplitude_time < 0.5
    }

    pub fn phase_running(self, config: Config) -> bool {
        let (wavelength, speed) = config.wave(self.indeterminate());
        self.amplitude > 0.0 && wavelength > 0.0 && speed > 0.0
    }

    pub fn running(self, config: Config, reduced: bool) -> bool {
        if reduced {
            return false;
        }
        !matches!(self.mode, Mode::Determinate)
            || self.amplitude_running()
            || self.phase_running(config)
    }

    pub fn advance(
        &mut self,
        dt: f64,
        amplitude_dt: f64,
        phase_dt: f64,
        config: Config,
        reduced: bool,
    ) {
        if reduced {
            return;
        }
        let wave_dt = match self.mode {
            Mode::Exit {
                cycle,
                elapsed,
                second,
            } if dt > 0.0 => {
                // A wave configuration change can freshly start just the phase
                // clock. Split only its own elapsed time across the handoff.
                phase_dt * ((exit_duration(cycle, second).1 - elapsed) / dt).clamp(0.0, 1.0)
            }
            _ => phase_dt,
        };
        self.advance_phase(wave_dt, config);
        self.amplitude_time = (self.amplitude_time + amplitude_dt).min(0.5);
        let t = (self.amplitude_time / 0.5) as f32;
        let fraction = if self.from_amplitude < self.target_amplitude {
            MaterialEasing::Standard.transform(t)
        } else {
            MaterialEasing::EmphasizedAccelerate.transform(t)
        };
        self.amplitude =
            self.from_amplitude + (self.target_amplitude - self.from_amplitude) * fraction;
        match self.mode {
            Mode::Determinate => {}
            Mode::Indeterminate { cycle, second } => {
                let total = cycle + dt;
                let cycle = total % 1.750;
                let second = second || total >= 1.750;
                // Cx has no scaled animation clock. Keep the cycle running until
                // this frame samples it, then apply the strict head-delay cutoff
                // in float milliseconds, before rounding for keyframe lookup.
                if self.progress.is_finite() {
                    let second = second && (cycle * 1000.0) as f32 > 650.0;
                    if !second && cycle >= 1.250 {
                        self.mode = Mode::Enter { elapsed: 0.0 };
                        self.handoff = 0.0;
                        self.retarget(self.determinate_amplitude, true);
                        self.advance_phase(0.0, config);
                    } else {
                        self.mode = Mode::Exit {
                            cycle,
                            elapsed: 0.0,
                            second,
                        };
                    }
                } else {
                    self.mode = Mode::Indeterminate { cycle, second };
                }
            }
            Mode::Exit {
                cycle,
                elapsed,
                second,
            } => {
                let duration = exit_duration(cycle, second).1;
                let time = elapsed + dt;
                if time >= duration {
                    self.mode = Mode::Enter { elapsed: 0.0 };
                    self.handoff = 0.0;
                    self.retarget(self.determinate_amplitude, true);
                    self.advance_phase(phase_dt - wave_dt, config);
                    self.advance_enter(time - duration);
                } else {
                    self.mode = Mode::Exit {
                        cycle,
                        elapsed: time,
                        second,
                    };
                }
            }
            Mode::Enter { elapsed } => self.advance_enter(elapsed + dt),
        }
    }

    fn advance_phase(&mut self, dt: f64, config: Config) {
        let (wavelength, speed) = config.wave(self.indeterminate());
        if wavelength > 0.0 && speed > 0.0 {
            let period =
                ((f64::from(wavelength) / f64::from(speed) * 1000.0).round() / 1000.0).max(0.05);
            self.phase = (self.phase + (dt % period) / period) % 1.0;
        } else {
            self.phase = 0.0;
        }
    }

    fn advance_enter(&mut self, elapsed: f64) {
        // EasingLinearCubicBezier is the identity, not a standard spatial curve.
        self.handoff = (elapsed / 0.5).clamp(0.0, 1.0) as f32;
        self.mode = if elapsed >= 0.5 {
            Mode::Determinate
        } else {
            Mode::Enter { elapsed }
        };
    }

    pub fn fractions(self) -> ([f32; 4], usize) {
        let (cycle, second) = match self.mode {
            Mode::Indeterminate { cycle, second } => (cycle, second),
            Mode::Exit {
                cycle,
                elapsed,
                second,
            } => (exit_clock(cycle, elapsed, second), second),
            _ => return ([0.0, self.progress * self.handoff, 0.0, 0.0], 1),
        };
        let millis = (cycle * 1000.0).round() as f32;
        (
            [
                keyframe(millis, 250.0, 1000.0),
                keyframe(millis, 0.0, 1000.0),
                if second {
                    keyframe(millis, 900.0, 850.0)
                } else {
                    0.0
                },
                if second {
                    keyframe(millis, 650.0, 850.0)
                } else {
                    0.0
                },
            ],
            2,
        )
    }

    pub fn validate(self) -> Result<(), ProgressIndicatorError> {
        let (fractions, _) = self.fractions();
        if !self.phase.is_finite()
            || ![self.amplitude, self.handoff]
                .into_iter()
                .chain(fractions)
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        {
            return Err(ProgressIndicatorError::UnrepresentableSample);
        }
        Ok(())
    }
}

fn exit_distance(time: f64) -> f64 {
    if time <= 0.150 {
        time + 5.0 * time * time
    } else {
        0.2625 + 2.5 * (time - 0.150)
    }
}

fn exit_duration(cycle: f64, second: bool) -> (f64, f64) {
    let distance = ((if second { 1.750 } else { 1.250 }) - cycle).max(0.0);
    let duration = if distance <= 0.2625 {
        ((1.0 + 20.0 * distance).sqrt() - 1.0) / 10.0
    } else {
        0.150 + (distance - 0.2625) / 2.5
    };
    // Compose rounds the tween duration to milliseconds.
    (duration, ((duration * 1000.0).round() / 1000.0).max(0.001))
}

fn exit_clock(cycle: f64, elapsed: f64, second: bool) -> f64 {
    let (raw, rounded) = exit_duration(cycle, second);
    cycle + exit_distance(elapsed / rounded * raw)
}

fn keyframe(time: f32, delay: f32, duration: f32) -> f32 {
    MaterialEasing::EmphasizedAccelerate.transform(((time - delay) / duration).clamp(0.0, 1.0))
}
