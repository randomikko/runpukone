//! Ready-made kits: a sample for each track, downloaded when the user asks for
//! one. This is the only thing that the app uses the network for.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use eframe::egui;
use runpukone_core::{Controller, Sample, TRACK_NAMES, TRACKS};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::files::Files;

/// The Stargate sample pack, all of it in the public domain (CC0). Always the
/// same version, so that a kit never changes.
const PACK: &str = "https://raw.githubusercontent.com/stargatedaw/stargate-sample-pack/\
                    dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/stargate-sample-pack";
/// The largest file in the kits has under 2 MB.
const LARGEST_FILE: u64 = 8_000_000;

pub struct ReadyKit {
    pub name: &'static str,
    about: &'static str,
    /// How much there is to download.
    pub size: &'static str,
    /// In track order. A track without one gets its synthesized voice.
    files: [Option<&'static str>; TRACKS],
}

pub static KITS: [ReadyKit; 6] = [
    ReadyKit {
        name: "Acoustic",
        about: "Recorded drums by Karoryfer, Versilian Studios and bastianpusch.",
        size: "4.1 MB",
        files: [
            Some("karoryfer/kicks/kick_Szpaderski_24_dampened.wav"),
            Some("karoryfer/snares/snare_12x5.wav"),
            Some("freesound/drums/clap/493707__bastianpusch__handclap01.wav"),
            Some("karoryfer/hihats/hihat_BRD_closed.wav"),
            Some("karoryfer/hihats/hihat_BRD_open.wav"),
            Some("karoryfer/toms/tom_Szpaderski_14.wav"),
            Some(
                "sgossner/VCSL/Membranophones/Snare%20Drum,%20Modern%203/\
                 Snare4_rimshot_v4_rr1_Mid.wav",
            ),
            Some("sgossner/VCSO-2-CE/Percussion/Cowbell1_Hit_v1_rr1_Sum.wav"),
        ],
    },
    ReadyKit {
        name: "Distorted",
        about: "Electronic drums by Fugue State Audio.",
        size: "1.1 MB",
        files: [
            Some("fugue-state-audio/drums/kicks/distkit-kick.wav"),
            Some("fugue-state-audio/drums/snares/distkit-snare.wav"),
            Some("fugue-state-audio/drums/claps/distkit-clap.wav"),
            Some("fugue-state-audio/drums/hihats/distkit-hatclsd.wav"),
            Some("fugue-state-audio/drums/hihats/distkit-hatopen.wav"),
            Some("fugue-state-audio/drums/toms/distkit-midtom.wav"),
            None,
            Some("fugue-state-audio/drums/percussion/distkit-cowbell.wav"),
        ],
    },
    ReadyKit {
        name: "SDB",
        about: "Electronic drums by Fugue State Audio.",
        size: "0.9 MB",
        files: [
            Some("fugue-state-audio/drums/kicks/sdbkit-kick.wav"),
            Some("fugue-state-audio/drums/snares/sdbkit-snare.wav"),
            Some("fugue-state-audio/drums/claps/sdbkit-clap.wav"),
            Some("fugue-state-audio/drums/hihats/sdbkit-hatclsd.wav"),
            Some("fugue-state-audio/drums/hihats/sdbkit-hatopen.wav"),
            Some("fugue-state-audio/drums/toms/sdbkit-midtom.wav"),
            None,
            None,
        ],
    },
    ReadyKit {
        name: "Synth",
        about: "Electronic drums by Fugue State Audio.",
        size: "1.0 MB",
        files: [
            Some("fugue-state-audio/drums/kicks/synthkit-kick.wav"),
            Some("fugue-state-audio/drums/snares/synthkit-snare.wav"),
            Some("fugue-state-audio/drums/claps/synthkit-clap.wav"),
            Some("fugue-state-audio/drums/hihats/synthkit-hatclsd.wav"),
            Some("fugue-state-audio/drums/hihats/synthkit-hatopen.wav"),
            Some("fugue-state-audio/drums/toms/synthkit-midtom.wav"),
            None,
            None,
        ],
    },
    ReadyKit {
        name: "X0X 1",
        about: "Electronic drums by Fugue State Audio.",
        size: "0.9 MB",
        files: [
            Some("fugue-state-audio/drums/kicks/x0xproc1-kick.wav"),
            Some("fugue-state-audio/drums/snares/x0xproc1-snare.wav"),
            Some("fugue-state-audio/drums/claps/x0xproc1-clap.wav"),
            Some("fugue-state-audio/drums/hihats/x0xproc1-hatclsd.wav"),
            Some("fugue-state-audio/drums/hihats/x0xproc1-hatopen.wav"),
            Some("fugue-state-audio/drums/toms/x0xproc1-midtom.wav"),
            Some("fugue-state-audio/drums/percussion/x0xproc1-rimshot.wav"),
            None,
        ],
    },
    ReadyKit {
        name: "X0X 2",
        about: "Electronic drums by Fugue State Audio.",
        size: "1.4 MB",
        files: [
            Some("fugue-state-audio/drums/kicks/x0xproc2-kick.wav"),
            Some("fugue-state-audio/drums/snares/x0xproc2-snare.wav"),
            Some("fugue-state-audio/drums/claps/x0xproc2-clap.wav"),
            Some("fugue-state-audio/drums/hihats/x0xproc2-hatclsd.wav"),
            Some("fugue-state-audio/drums/hihats/x0xproc2-hatopen.wav"),
            Some("fugue-state-audio/drums/toms/x0xproc2-midtom.wav"),
            Some("fugue-state-audio/drums/percussion/x0xproc2-rimshot.wav"),
            Some("fugue-state-audio/drums/percussion/x0xproc2-cowbell.wav"),
        ],
    },
];

impl ReadyKit {
    /// Who made it, on what terms, and which tracks it leaves out.
    pub fn details(&self) -> String {
        let missing = TRACK_NAMES.iter().zip(&self.files);
        let missing: Vec<_> = missing
            .filter_map(|(name, file)| file.is_none().then_some(*name))
            .collect();
        let mut details = format!("{} Free for any use (CC0).", self.about);
        if !missing.is_empty() {
            let missing = missing.join(" and ");
            details += &format!(" Still synthesized: {missing}.");
        }
        details
    }

    fn sample_count(&self) -> usize {
        self.files.iter().flatten().count()
    }
}

#[derive(Default)]
pub struct KitLoader {
    download: Option<Download>,
}

struct Download {
    kit: &'static ReadyKit,
    /// The project that the kit was asked for.
    project: u64,
    samples: [Option<Sample>; TRACKS],
    /// Samples and their tracks as they arrive, or why one didn't. It ends when
    /// there are no more, and dropping it cancels the rest.
    arrivals: Receiver<Result<(usize, Sample), String>>,
}

impl KitLoader {
    /// Starts a download. If there is one already, it is cancelled.
    pub fn start(&mut self, kit: &'static ReadyKit, controller: &Controller, ctx: &egui::Context) {
        let (sender, arrivals) = channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let agent = agent(true);
            for (track, file) in kit.files.iter().enumerate() {
                let Some(file) = file else { continue };
                let sample = fetch(&agent, &format!("{PACK}/{file}"));
                let failed = sample.is_err();
                let cancelled = sender.send(sample.map(|sample| (track, sample))).is_err();
                if failed || cancelled {
                    break;
                }
                ctx.request_repaint();
            }
            drop(sender);
            ctx.request_repaint();
        });
        self.download = Some(Download {
            kit,
            project: controller.project_number(),
            samples: Default::default(),
            arrivals,
        });
    }

    pub fn cancel(&mut self) {
        self.download = None;
    }

    pub fn is_loading(&self) -> bool {
        self.download.is_some()
    }

    /// How far the download is, in words.
    pub fn progress(&self) -> Option<String> {
        let Download { kit, samples, .. } = self.download.as_ref()?;
        let done = samples.iter().flatten().count();
        let all = kit.sample_count();
        Some(format!("Getting the kit “{}”: {done} of {all}", kit.name))
    }

    /// Cancels the download if the project that it was for has been closed.
    pub fn follow_project(&mut self, controller: &Controller) {
        let number = controller.project_number();
        self.download.take_if(|download| download.project != number);
    }

    /// Loads the kit once all of it is here, and returns what to say about that.
    /// If something went wrong, it tells so and leaves the tracks alone. Not to
    /// be called while something else [is asked](Files::is_asking), nor in the
    /// middle of an edit, which the kit would become a part of.
    pub fn take_news(&mut self, controller: &mut Controller, files: &mut Files) -> Option<String> {
        let download = self.download.as_mut()?;
        let problem = loop {
            match download.arrivals.try_recv() {
                Ok(Ok((track, sample))) => download.samples[track] = Some(sample),
                Ok(Err(problem)) => break Some(problem),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => break None,
            }
        };
        let Download { kit, samples, .. } = self.download.take()?;
        let complete = samples.iter().flatten().count() == kit.sample_count();
        if problem.is_none() && complete {
            controller.load_kit(samples);
            return Some(format!("Loaded the kit “{}”", kit.name));
        }
        let problem = problem.unwrap_or("The download stopped.".into());
        files.tell(
            format!("Can't get the kit “{}”", kit.name),
            format!("{problem}\nYour tracks are as they were."),
        );
        None
    }
}

/// Uses the system's own encryption and certificates.
fn agent(https_only: bool) -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let config = Agent::config_builder()
        .tls_config(tls)
        .https_only(https_only)
        .timeout_connect(Some(Duration::from_secs(10)))
        // For each file.
        .timeout_global(Some(Duration::from_secs(60)))
        .build();
    config.into()
}

fn fetch(agent: &Agent, url: &str) -> Result<Sample, String> {
    let contents = agent.get(url).call().and_then(|mut response| {
        let body = response.body_mut().with_config();
        body.limit(LARGEST_FILE).read_to_vec()
    });
    let contents = contents.map_err(|error| match error {
        ureq::Error::StatusCode(code) => {
            format!("GitHub, where the kits are, answered with error {code}. Try again later.")
        }
        error => format!("Check that this computer is online ({error})."),
    })?;
    let name = url.rsplit('/').next().unwrap_or(url);
    let name = name.strip_suffix(".wav").unwrap_or(name);
    Sample::from_wav(name.into(), &contents).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// What becomes of a file when the server answers with `answer`.
    fn fetched(answer: Vec<u8>) -> Result<Sample, String> {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/Boom.wav", server.local_addr().unwrap());
        let serving = thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]).unwrap();
            stream.write_all(&answer).unwrap();
        });
        let sample = fetch(&agent(false), &url);
        serving.join().unwrap();
        sample
    }

    /// An answer with a tenth of a second of sound.
    fn answer() -> Vec<u8> {
        let sound: Vec<u8> = (0..800_i16)
            .flat_map(|i| (i % 50 * 600).to_le_bytes())
            .collect();
        let mut file = b"RIFF\x64\x06\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        file.extend(8000_u32.to_le_bytes());
        file.extend(16_000_u32.to_le_bytes());
        file.extend(b"\x02\0\x10\0data");
        file.extend((sound.len() as u32).to_le_bytes());
        file.extend(sound);
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", file.len());
        let mut answer = head.into_bytes();
        answer.extend(file);
        answer
    }

    #[test]
    fn a_whole_file_becomes_a_sample() {
        assert_eq!(fetched(answer()).unwrap().name(), "Boom");
    }

    /// The reader of WAV files takes one that ends too early for a recording that
    /// was never finished.
    #[test]
    fn a_file_cut_off_on_the_way_is_refused() {
        let mut answer = answer();
        answer.truncate(answer.len() - 100);
        assert!(fetched(answer).unwrap_err().contains("online"));
    }

    #[test]
    fn an_error_from_the_server_is_told() {
        let answer = b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n";
        assert!(fetched(answer.to_vec()).unwrap_err().contains("429"));
    }

    #[test]
    #[ignore = "downloads all the kits"]
    fn every_file_of_every_kit_can_be_loaded() {
        let agent = agent(true);
        for file in KITS.iter().flat_map(|kit| kit.files.iter().flatten()) {
            let sample = fetch(&agent, &format!("{PACK}/{file}"));
            assert!(sample.is_ok(), "{file}: {}", sample.unwrap_err());
        }
    }
}
