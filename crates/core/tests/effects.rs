//! The shared reverb and delay, and what each track sends to them.

mod common;
use common::*;
use runpukone_core::Action::{self, *};
use runpukone_core::{Delay, FEEDBACK_RANGE, Knob, LIMITER_CEILING, NoteLength, Reverb, Sends};

/// Sends that go only to the delay.
fn to_delay(track: usize, delay: f64) -> Action {
    let sends = Sends { reverb: 0.0, delay };
    SetSends { track, sends }
}

/// Sends that go only to the reverb.
fn to_reverb(track: usize, reverb: f64) -> Action {
    let sends = Sends { reverb, delay: 0.0 };
    SetSends { track, sends }
}

/// A single echo.
fn one_echo(time: NoteLength) -> Action {
    SetDelay(Delay {
        time,
        feedback: 0.0,
        ..Delay::default()
    })
}

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

fn loudness(audio: &[f64]) -> f64 {
    (audio.iter().map(|s| s * s).sum::<f64>() / audio.len() as f64).sqrt()
}

fn biggest_jump(audio: &[f64]) -> f64 {
    audio
        .windows(2)
        .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump))
}

/// How often the wave crosses zero upwards, in hertz at 48 kHz: a measure of
/// brightness.
fn brightness(audio: &[f64]) -> f64 {
    let crossings = audio.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
    crossings.count() as f64 * 48_000.0 / audio.len() as f64
}

/// What the effects add: the left channel after some actions, less what it is
/// without any sends.
fn added(sample_rate: f64, actions: &[Action], frames: usize) -> Vec<f64> {
    let render = |with_sends: bool| {
        let mut rig = Rig::new(sample_rate);
        for &action in actions {
            if with_sends || !matches!(action, SetSends { .. }) {
                rig.act(action);
            }
        }
        rig.render(frames);
        rig.left
    };
    let (wet, dry) = (render(true), render(false));
    wet.iter().zip(dry).map(|(wet, dry)| wet - dry).collect()
}

/// The first frame that is louder than -80 dB.
fn onset(audio: &[f64]) -> usize {
    audio.iter().position(|s| s.abs() > 1e-4).expect("a sound")
}

#[test]
fn the_echo_comes_a_note_length_after_the_hit_at_any_tempo_and_sample_rate() {
    use NoteLength::*;
    for (sample_rate, tempo, time, expected) in [
        // At 120 BPM a quarter note lasts half a second.
        (48_000.0, 120.0, Quarter, 24_000),
        (48_000.0, 120.0, Sixteenth, 6000),
        (48_000.0, 120.0, EighthTriplet, 8000),
        (48_000.0, 120.0, Eighth, 12_000),
        (48_000.0, 120.0, QuarterTriplet, 16_000),
        (48_000.0, 120.0, DottedEighth, 18_000),
        (48_000.0, 120.0, DottedQuarter, 36_000),
        (48_000.0, 120.0, Half, 48_000),
        // The shortest and the longest there are.
        (48_000.0, 400.0, Sixteenth, 1800),
        (48_000.0, 10.0, Half, 576_000),
        (48_000.0, 400.0, EighthTriplet, 2400),
        (48_000.0, 400.0, DottedEighth, 5400),
        (48_000.0, 10.0, Sixteenth, 72_000),
        (48_000.0, 10.0, DottedQuarter, 432_000),
        (192_000.0, 10.0, Half, 2_304_000),
        (44_100.0, 90.0, Eighth, 14_700),
        (96_000.0, 100.0, Quarter, 57_600),
    ] {
        let play = PlayVoice { track: RIMSHOT };
        let actions = [
            SetTempo(tempo),
            one_echo(time),
            to_delay(RIMSHOT, 100.0),
            play,
        ];
        let echo = added(sample_rate, &actions, expected + 2000);
        let mut dry = Rig::new(sample_rate);
        dry.act(play).render(2000);
        let late = onset(&echo) as i64 - onset(&dry.left) as i64 - expected as i64;
        assert!(
            (0..=3).contains(&late),
            "{time:?} at {tempo} BPM and {sample_rate} Hz is {late} frames late"
        );
    }
}

#[test]
fn feedback_sets_how_the_echoes_fade() {
    let echoes = |feedback| {
        let time = NoteLength::Eighth;
        let delay = Delay {
            time,
            feedback,
            ..Delay::default()
        };
        let play = PlayVoice { track: RIMSHOT };
        let actions = [SetDelay(delay), to_delay(RIMSHOT, 100.0), play];
        let added = added(48_000.0, &actions, 60_000);
        // An eighth is 12 000 samples.
        [1, 2, 3].map(|echo| peak(&added[echo * 12_000..(echo + 1) * 12_000]))
    };
    let [first, second, _] = echoes(0.0);
    assert!(first > 0.05);
    assert_eq!(second, 0.0);
    let [first, second, third] = echoes(60.0);
    assert!((0.3..0.6).contains(&(second / first)));
    assert!((0.3..0.6).contains(&(third / second)));
}

#[test]
fn a_track_that_sends_nothing_changes_nothing_whatever_the_effects_are_set_to() {
    let render = |turned: bool| {
        let mut rig = Rig::new(48_000.0);
        rig.all_steps();
        if turned {
            rig.act(SetReverb(Reverb {
                decay: 100.0,
                tone: 100.0,
            }))
            .act(SetDelay(Delay {
                time: NoteLength::Sixteenth,
                feedback: 90.0,
                tone: 100.0,
            }));
        }
        rig.act(Play).render(100_000);
        (rig.left, rig.right)
    };
    assert!(render(true) == render(false));

    // And while another track does send, its sound comes through as it is.
    let kick = [
        PlayVoice { track: KICK },
        to_reverb(SNARE, 100.0),
        to_delay(CLAP, 100.0),
    ];
    assert_eq!(peak(&added(48_000.0, &kick, 48_000)), 0.0);
}

#[test]
fn every_track_has_sends_of_its_own() {
    for effect in [to_reverb, to_delay] {
        for track in 0..8 {
            let play = PlayVoice { track };
            let half = added(48_000.0, &[effect(track, 50.0), play], 48_000);
            let full = added(48_000.0, &[effect(track, 100.0), play], 48_000);
            assert!(peak(&half) > 0.001, "track {track}");
            assert!(loudness(&full) > 2.0 * loudness(&half), "track {track}");
        }
    }
}

#[test]
fn sends_come_after_level_and_pan() {
    let echo = |knob, value| {
        let mut rig = Rig::new(48_000.0);
        rig.act(SetKnob {
            track: SNARE,
            knob,
            value,
        });
        rig.act(one_echo(NoteLength::Quarter))
            .act(to_delay(SNARE, 100.0))
            .act(PlayVoice { track: SNARE })
            .render(48_000);
        // The echo alone, half a second after the hit.
        (peak(&rig.left[24_000..]), peak(&rig.right[24_000..]))
    };
    assert_eq!(echo(Knob::Level, 0.0), (0.0, 0.0));
    let (normal, _) = echo(Knob::Level, 50.0);
    assert!((echo(Knob::Level, 100.0).0 / normal - 2.0).abs() < 0.01);
    let (left, right) = echo(Knob::Pan, -100.0);
    assert!(left > 0.05 && right == 0.0);
}

#[test]
fn the_reverb_starts_soon_after_the_hit_and_spreads_to_both_sides() {
    let mut rig = Rig::new(48_000.0);
    let pan = SetKnob {
        track: RIMSHOT,
        knob: Knob::Pan,
        value: -100.0,
    };
    rig.act(pan)
        .act(to_reverb(RIMSHOT, 100.0))
        .act(PlayVoice { track: RIMSHOT })
        .render(48_000);
    // The hit itself is only on the left, so all of the right is reverb.
    assert!(peak(&rig.right[..2400]) > 0.001);
    let (left, right) = (&rig.left[9600..24_000], &rig.right[9600..24_000]);
    assert!((0.7..1.4).contains(&(loudness(left) / loudness(right))));
    assert!(left != right);
}

/// Seconds until the reverb of a snare stays 60 dB below its peak.
fn reverb_seconds(decay: f64) -> f64 {
    let reverb = Reverb {
        decay,
        ..Reverb::default()
    };
    let play = PlayVoice { track: SNARE };
    let actions = [SetReverb(reverb), to_reverb(SNARE, 100.0), play];
    let tail = added(48_000.0, &actions, 10 * 48_000);
    let threshold = peak(&tail) / 1000.0;
    tail.iter().rposition(|s| s.abs() > threshold).unwrap() as f64 / 48_000.0
}

#[test]
fn decay_goes_from_a_small_room_to_a_huge_hall() {
    assert!((0.2..0.6).contains(&reverb_seconds(0.0)));
    assert!((1.0..2.0).contains(&reverb_seconds(50.0)));
    assert!((4.0..8.0).contains(&reverb_seconds(100.0)));
}

#[test]
fn tone_makes_the_reverb_and_the_echoes_brighter() {
    let play = PlayVoice { track: SNARE };
    let reverb = |tone| {
        let reverb = Reverb {
            tone,
            ..Reverb::default()
        };
        let actions = [SetReverb(reverb), to_reverb(SNARE, 100.0), play];
        brightness(&added(48_000.0, &actions, 24_000)[4800..])
    };
    let echo = |tone| {
        let delay = Delay {
            tone,
            time: NoteLength::Quarter,
            ..Delay::default()
        };
        let actions = [SetDelay(delay), to_delay(SNARE, 100.0), play];
        brightness(&added(48_000.0, &actions, 36_000)[24_000..])
    };
    let tones = [0.0, 50.0, 100.0];
    for [dark, normal, bright] in [tones.map(reverb), tones.map(echo)] {
        assert!(
            1.15 * dark < normal && 1.15 * normal < bright,
            "{dark}, {normal}, {bright}"
        );
    }
}

/// A tempo between the ends of the range.
fn some_tempo(i: usize) -> Action {
    SetTempo(10.0 + (i * 73 % 391) as f64)
}

/// The effects turned up as far as they go.
fn everything_up(time: NoteLength) -> Vec<Action> {
    let mut actions = vec![
        SetReverb(Reverb {
            decay: 100.0,
            tone: 100.0,
        }),
        SetDelay(Delay {
            time,
            feedback: *FEEDBACK_RANGE.end(),
            tone: 100.0,
        }),
    ];
    let sends = Sends {
        reverb: 100.0,
        delay: 100.0,
    };
    actions.extend((0..8).map(|track| SetSends { track, sends }));
    actions
}

#[test]
fn the_reverb_and_the_echoes_ring_out_after_stopping() {
    let play = |stop: bool| {
        let mut rig = Rig::new(48_000.0);
        rig.track_steps(SNARE, &[0]);
        rig.act(to_delay(SNARE, 100.0)).act(SetSends {
            track: SNARE,
            sends: Sends {
                reverb: 100.0,
                delay: 100.0,
            },
        });
        rig.act(Play).render(2048);
        if stop {
            rig.act(Stop);
        }
        // Up to just before the snare comes again at 96 000.
        rig.render(90_000);
        rig.left
    };
    let stopped = play(true);
    assert!(stopped == play(false));
    assert!(peak(&stopped[48_000..]) > 0.001);
}

#[test]
fn a_muted_track_sends_nothing_new_while_what_it_has_sent_rings_on() {
    for effect in [to_reverb, to_delay] {
        // A snare, and then another that is only heard if the track isn't muted.
        let render = |second: bool, mute: bool| {
            let mut rig = Rig::with_block(48_000.0, 480);
            rig.act(effect(SNARE, 100.0))
                .act(PlayVoice { track: SNARE })
                .render(9600);
            if mute {
                rig.act(ToggleMute { track: SNARE });
            }
            rig.render(4800);
            if second {
                rig.act(PlayVoice { track: SNARE });
            }
            rig.render(48_000);
            rig.left
        };
        let muted = render(true, true);
        assert!(muted == render(false, true));
        assert!(muted != render(true, false));
        assert!(peak(&muted[14_400..]) > 0.005, "the tail rings on");
    }
}

#[test]
fn every_tail_ends_in_true_silence_even_with_everything_turned_up() {
    for (sample_rate, tempo, time, seconds) in [
        (8000, 400.0, NoteLength::Sixteenth, 40),
        (48_000, 400.0, NoteLength::Sixteenth, 40),
        // Each echo takes 3 seconds, and there are over a hundred.
        (8000, 40.0, NoteLength::Half, 460),
    ] {
        let mut rig = Rig::new(f64::from(sample_rate));
        rig.all_steps();
        for action in everything_up(time) {
            rig.act(action);
        }
        let sample_rate = sample_rate as usize;
        rig.act(SetTempo(tempo)).act(Play).render(20 * sample_rate);
        for channel in [&rig.left, &rig.right] {
            assert!(channel.iter().all(|s| s.abs() <= LIMITER_CEILING));
        }
        rig.act(Stop).render(seconds * sample_rate);
        assert_eq!(peak(&rig.left[(19 + seconds) * sample_rate..]), 0.0);
        assert!(!rig.renderer.is_ringing());
    }
}

#[test]
fn the_output_is_valid_and_the_tail_ends_however_the_settings_move() {
    let mut rig = Rig::with_block(48_000.0, 480);
    rig.all_steps().act(Play);
    let turn = |rig: &mut Rig, i: usize| {
        for action in everything_up(NoteLength::ALL[i / 7 % 8]) {
            rig.act(action);
        }
        rig.act(some_tempo(i));
        if i.is_multiple_of(3) {
            rig.act(SetReverb(Reverb {
                decay: 0.0,
                tone: 0.0,
            }));
        }
        rig.render(480);
    };
    for i in 0..1000 {
        rig.act(SetDrive([0.0, 50.0, 100.0][i / 50 % 3]));
        turn(&mut rig, i);
    }
    assert!(rig.left.iter().all(|s| s.abs() <= LIMITER_CEILING));
    rig.act(SetDrive(0.0));
    // The settings go on moving after the last hit.
    rig.act(Stop);
    for i in 0..12_000 {
        turn(&mut rig, i);
    }
    assert_eq!(peak(&rig.left[12_900 * 480..]), 0.0);
}

#[test]
fn the_renderer_knows_when_everything_has_died_away() {
    let mut rig = Rig::with_block(48_000.0, 480);
    assert!(!rig.renderer.is_ringing());
    let sends = Sends {
        reverb: 30.0,
        delay: 30.0,
    };
    rig.act(SetSends {
        track: SNARE,
        sends,
    });
    rig.act(PlayVoice { track: SNARE });
    rig.render(480);
    while rig.renderer.is_ringing() {
        rig.render(480);
        assert!(rig.left.len() < 20 * 48_000, "it never ends");
    }
    let end = rig.left.len();
    assert!(end > 48_000);
    rig.render(5 * 48_000);
    assert_eq!(peak(&rig.left[end..]), 0.0);
    assert_eq!(peak(&rig.right[end..]), 0.0);
    // It didn't take much longer than what can be heard.
    let heard = rig.left.iter().rposition(|s| s.abs() > 1e-7).unwrap();
    assert!(end - heard < 48_000);
}

/// A long kick, quiet enough to stay clear of the limiter, sent to an effect, after some actions, with a change
/// `moment` frames after it. Only what comes back from the effects.
fn kick_with_change(set_up: &[Action], change: Option<Action>, moment: usize) -> Vec<f64> {
    let render = |wet: bool| {
        let mut rig = Rig::with_block(48_000.0, 48);
        for (knob, value) in [(Knob::Decay, 100.0), (Knob::Level, 20.0)] {
            let track = KICK;
            rig.act(SetKnob { track, knob, value });
        }
        for &action in set_up {
            if wet || !matches!(action, SetSends { .. }) {
                rig.act(action);
            }
        }
        rig.act(PlayVoice { track: KICK }).render(moment);
        if let Some(change) = change
            && (wet || !matches!(change, SetSends { .. }))
        {
            rig.act(change);
        }
        rig.render(48_000);
        rig.left
    };
    let (wet, dry) = (render(true), render(false));
    wet.iter().zip(dry).map(|(wet, dry)| wet - dry).collect()
}

#[test]
fn changing_the_tempo_or_any_setting_while_the_effects_ring_does_not_click() {
    let delay = |time, feedback, tone| {
        SetDelay(Delay {
            time,
            feedback,
            tone,
        })
    };
    let reverb = |decay, tone| SetReverb(Reverb { decay, tone });
    let time = NoteLength::Eighth;
    let echoing = [delay(time, 60.0, 50.0), to_delay(KICK, 100.0)];
    let bright = [delay(time, 60.0, 100.0), to_delay(KICK, 100.0)];
    let ringing = [to_reverb(KICK, 100.0)];
    let bright_room = [reverb(50.0, 100.0), to_reverb(KICK, 100.0)];
    let dry: [Action; 0] = [];
    for (set_up, change) in [
        (&echoing[..], SetTempo(121.0)),
        (&echoing, SetTempo(119.0)),
        (&echoing, SetTempo(400.0)),
        (&echoing, SetTempo(10.0)),
        (&echoing, delay(NoteLength::Half, 60.0, 50.0)),
        (&echoing, delay(NoteLength::Sixteenth, 60.0, 50.0)),
        (&echoing, delay(time, 0.0, 50.0)),
        (&echoing, delay(time, 90.0, 50.0)),
        (&echoing, delay(time, 60.0, 0.0)),
        (&bright, delay(time, 60.0, 0.0)),
        (&echoing, to_delay(KICK, 0.0)),
        (&ringing, reverb(0.0, 50.0)),
        (&ringing, reverb(100.0, 50.0)),
        (&ringing, reverb(50.0, 0.0)),
        (&bright_room, reverb(50.0, 0.0)),
        (&ringing, to_reverb(KICK, 0.0)),
        (&dry, to_reverb(KICK, 100.0)),
        (&dry, to_delay(KICK, 100.0)),
    ] {
        // In the middle of the kick, of its first echo, and of the second,
        // where no attack is near.
        for moment in [7200, 19_200, 31_200] {
            let changed = kick_with_change(set_up, Some(change), moment);
            let still = kick_with_change(set_up, None, moment);
            assert!(changed[..moment] == still[..moment]);
            if moment < 12_000 {
                assert!(changed != still, "{change:?} is not heard");
            }
            // What is done to the echoes' input is heard an eighth later.
            let same_time = match change {
                SetTempo(_) => false,
                SetDelay(delay) => delay.time == time,
                _ => true,
            };
            let later = same_time.then_some(moment + 12_000);
            for start in [moment].into_iter().chain(later) {
                // The swings of a 50 Hz tone, as loud as this one can get.
                let jump = biggest_jump(&changed[start - 1..start + 2400]);
                assert!(jump < 0.012, "{change:?} at {moment}: {jump}");
            }
        }
    }
}

#[test]
fn a_change_of_tempo_does_not_bend_the_pitch_of_the_echoes() {
    let set_up = [
        SetDelay(Delay {
            time: NoteLength::Quarter,
            feedback: 0.0,
            ..Delay::default()
        }),
        to_delay(KICK, 100.0),
    ];
    for tempo in [10.0, 60.0, 100.0, 118.0, 122.0, 150.0, 400.0] {
        // 200 ms into the echo, where the kick has settled at about 50 Hz.
        let moment = 24_000 + 9600;
        let echo = kick_with_change(&set_up, Some(SetTempo(tempo)), moment);
        for start in (moment..moment + 24_000).step_by(2400) {
            // About 5 waves in each tenth of a second, or silence.
            let pitch = brightness(&echo[start..start + 4800]);
            assert!(pitch <= 70.0, "{pitch} Hz after a change to {tempo} BPM");
        }
    }
}

#[test]
fn a_longer_delay_time_does_not_bring_back_what_has_had_its_echo() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.act(one_echo(NoteLength::Sixteenth))
        .act(to_delay(RIMSHOT, 100.0))
        .act(to_delay(CLOSED_HAT, 100.0))
        // Its echo has gone by at 12 000...
        .act(PlayVoice { track: RIMSHOT })
        .render(20_000)
        // ...but this one's has not when the time changes, so it comes later.
        .act(PlayVoice { track: CLOSED_HAT })
        .render(3000)
        .act(one_echo(NoteLength::Half))
        .render(80_000);
    let quiet = &rig.left[45_000..67_000];
    assert_eq!(peak(quiet), 0.0);
    assert!(peak(&rig.left[68_000..70_000]) > 0.01);

    // Nor do echoes from before a silence come back with the next hit.
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.act(one_echo(NoteLength::Sixteenth))
        .act(to_delay(RIMSHOT, 100.0))
        .act(PlayVoice { track: RIMSHOT })
        .render(30_000);
    assert!(!rig.renderer.is_ringing());
    rig.act(one_echo(NoteLength::Half))
        .act(PlayVoice { track: RIMSHOT })
        .render(70_000);
    assert_eq!(peak(&rig.left[45_000..77_000]), 0.0);
    assert!(peak(&rig.left[78_000..80_000]) > 0.01);
}

#[test]
fn settings_changed_in_silence_apply_fully_to_the_next_hit() {
    let snare = |rig: &mut Rig| {
        rig.act(PlayVoice { track: SNARE }).render(48_000);
    };
    let mut fresh = Rig::with_block(48_000.0, 480);
    for action in everything_up(NoteLength::Sixteenth) {
        fresh.act(action);
    }
    fresh.act(SetTempo(200.0));
    snare(&mut fresh);

    let mut used = Rig::with_block(48_000.0, 480);
    used.act(to_delay(RIMSHOT, 80.0))
        .act(PlayVoice { track: RIMSHOT })
        .render(480_000);
    for action in everything_up(NoteLength::Sixteenth) {
        used.act(action);
    }
    used.act(SetTempo(200.0)).render(480);
    snare(&mut used);
    assert!(used.left[480_480..] == fresh.left[..]);
}

#[test]
fn the_effects_sound_the_same_at_any_buffer_size() {
    let render = |block| {
        let mut rig = Rig::with_block(44_100.0, block);
        rig.all_steps();
        for action in everything_up(NoteLength::EighthTriplet) {
            rig.act(action);
        }
        rig.act(SetTempo(133.7)).act(Play).render(60_000);
        (rig.left, rig.right)
    };
    let expected = render(512);
    for block in [1, 17, 1023, 60_000] {
        assert!(render(block) == expected, "block size {block}");
    }
}

#[test]
fn effects_settings_stay_within_their_ranges() {
    let mut rig = Rig::new(48_000.0);
    let effects = |rig: &Rig| rig.controller.state().project.effects;
    let before = effects(&rig);
    for sends in before.sends {
        assert_eq!((sends.reverb, sends.delay), (0.0, 0.0));
    }
    let set = |rig: &mut Rig, value: f64| {
        rig.act(SetSends {
            track: 3,
            sends: Sends {
                reverb: value,
                delay: value,
            },
        })
        .act(SetReverb(Reverb {
            decay: value,
            tone: value,
        }))
        .act(SetDelay(Delay {
            time: NoteLength::Half,
            feedback: value,
            tone: value,
        }));
    };
    set(&mut rig, f64::NAN);
    set(&mut rig, f64::INFINITY);
    assert_eq!(effects(&rig), before);
    for (value, percent, feedback) in [(1000.0, 100.0, 90.0), (-1.0, 0.0, 0.0)] {
        set(&mut rig, value);
        let effects = effects(&rig);
        let (sends, reverb, delay) = (effects.sends[3], effects.reverb, effects.delay);
        assert_eq!((sends.reverb, sends.delay), (percent, percent));
        assert_eq!((reverb.decay, reverb.tone), (percent, percent));
        assert_eq!((delay.feedback, delay.tone), (feedback, percent));
        assert_eq!(effects.sends[2], before.sends[2]);
    }
}

#[test]
fn switching_the_pattern_leaves_the_tails_alone() {
    // The switch comes at 96 000, so the playing goes on for longer here.
    let render = |switch: bool| {
        let mut rig = Rig::new(48_000.0);
        let sends = Sends {
            reverb: 100.0,
            delay: 100.0,
        };
        rig.act(SetSends {
            track: SNARE,
            sends,
        });
        rig.track_steps(SNARE, &[15]);
        // The other pattern is empty, and the first one is silent from step 1.
        rig.act(Play).render(50_000);
        if switch {
            rig.act(ChoosePattern(1));
        }
        rig.render(130_000);
        assert_eq!(rig.controller.state().pattern, usize::from(switch));
        rig.left
    };
    let switched = render(true);
    assert!(switched == render(false));
    assert!(peak(&switched[97_000..]) > 0.01);
}

#[test]
fn opening_a_project_does_not_cut_off_the_tails_or_click() {
    // A project without steps or sends, whose effects are set differently.
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Beat.runpukone");
    let mut other = Rig::new(48_000.0);
    other
        .act(SetTempo(90.0))
        .act(SetReverb(Reverb {
            decay: 60.0,
            tone: 30.0,
        }))
        .act(one_echo(NoteLength::Eighth))
        .controller
        .save(&path)
        .unwrap();

    // It opens in the middle of the first echo of a kick, at 18 000.
    let moment = 22_800;
    let render = |open: &dyn Fn(&mut Rig)| {
        let mut rig = Rig::with_block(48_000.0, 48);
        let sends = Sends {
            reverb: 100.0,
            delay: 100.0,
        };
        rig.act(SetSends { track: KICK, sends });
        rig.steps(&[0]).act(Play).render(moment);
        open(&mut rig);
        assert!(rig.controller.state().playing);
        rig.render(60_000);
        rig.left
    };
    let still = render(&|_| {});
    let emptied = render(&|rig| rig.controller.new_project());
    let opened = render(&|rig| rig.controller.open(&path).unwrap());
    for changed in [&emptied, &opened] {
        assert!(changed[..moment] == still[..moment]);
        let near = moment - 1..moment + 4800;
        let (jump, allowed) = (
            biggest_jump(&changed[near.clone()]),
            biggest_jump(&still[near.clone()]),
        );
        assert!(jump < 1.5 * allowed, "{jump} over {allowed}");
        assert!(loudness(&changed[near.clone()]) > 0.5 * loudness(&still[near]));
    }
    // The default effects are those that rang before, so the later echoes and
    // the reverb are as they would have been.
    let later = moment + 4800..80_000;
    let ratio = loudness(&emptied[later.clone()]) / loudness(&still[later]);
    assert!((0.9..1.1).contains(&ratio), "{ratio}");
}
