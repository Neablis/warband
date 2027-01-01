//! Run many: whole fights on background threads, and the tab that shows what
//! they came to. The fights and every judgement of them are `sim`'s.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;

use bevy::prelude::*;
use bevy_egui::egui;
use sim::battle::{self, Anomaly, Odd, Party, Pick, Report, Unjudged};
use sim::fight::{self, Control, Draw, Stopped};
use sim::fighter::FighterId;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::STEPS_PER_SECOND;

/// The first seed of every run, so that two runs differ only in what was changed.
pub const FIRST_SEED: u64 = 1;
/// How wide a value beside its name may be before it wraps.
const VALUE_WIDTH: f32 = 200.0;

/// What a run was made of.
pub struct Run {
    pub file: ScenarioFile,
    pub tuning: Tuning,
    /// Seeds asked for, each fought as written and with the colours exchanged.
    pub count: u32,
    control: Arc<Control>,
}

struct Job {
    run: Run,
    thread: JoinHandle<Report>,
}

/// The run under way, or the last one finished.
#[derive(Resource, Default)]
pub struct Many {
    job: Option<Box<Job>>,
    result: Option<Box<(Run, Report)>>,
    error: Option<String>,
}

/// The threads wind down when the program does.
impl Drop for Many {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Many {
    /// Fights `count` seeds of `file` with `tuning` away from the frame loop.
    /// Does nothing while a run is under way.
    pub fn start(&mut self, file: ScenarioFile, tuning: Tuning, count: u32) {
        if self.job.is_some() {
            return;
        }
        if let Err(why) = file.validate() {
            self.error = Some(why);
            return;
        }
        // The battle is paused and locked while this runs, so the
        // batch takes every core; drawing a still frame is cheap.
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let control = Arc::new(Control {
            jobs: cores.max(1),
            ..Control::default()
        });
        let (theirs, numbers, shared) = (file.clone(), tuning.clone(), Arc::clone(&control));
        let spawned = std::thread::Builder::new()
            .name("run-many".to_owned())
            .spawn(move || battle::run(&theirs, &numbers, FIRST_SEED, count, &shared));
        match spawned {
            Ok(thread) => {
                self.result = None;
                self.error = None;
                self.job = Some(Box::new(Job {
                    run: Run {
                        file,
                        tuning,
                        count,
                        control,
                    },
                    thread,
                }));
            }
            Err(why) => self.error = Some(format!("no thread to run on: {why}")),
        }
    }

    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// Seeds done of seeds asked, while a run is under way.
    pub fn progress(&self) -> Option<(u32, u32)> {
        self.job.as_ref().map(|job| {
            // Each seed is two fights, one with the colours exchanged.
            (
                job.run.control.done.load(Ordering::Relaxed) / 2,
                job.run.count,
            )
        })
    }

    /// No further fight is started; the ones under way are finished.
    pub fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.run.control.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Takes up a finished run. Never waits for one.
    pub fn poll(&mut self) {
        if !self
            .job
            .as_ref()
            .is_some_and(|job| job.thread.is_finished())
        {
            return;
        }
        let Some(job) = self.job.take() else {
            return;
        };
        let Job { run, thread } = *job;
        match thread.join() {
            Ok(report) => self.result = Some(Box::new((run, report))),
            Err(_) => self.error = Some("The run failed: see the terminal.".to_owned()),
        }
    }

    pub fn result(&self) -> Option<(&Run, &Report)> {
        self.result.as_deref().map(|(run, report)| (run, report))
    }

    /// Whether the last run was of exactly this fight with these numbers, so
    /// that its seeds still give its fights.
    pub fn is_of(&self, file: &ScenarioFile, tuning: &Tuning) -> bool {
        self.result()
            .is_some_and(|(run, _)| run.file == *file && run.tuning == *tuning)
    }
}

/// What the tab asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Run(u32),
    Cancel,
    /// Start the run's fight of `seed`, with the person in it or only watching.
    Load {
        seed: u64,
        watch: bool,
    },
}

/// `file` and `tuning` are what a run started now would be of.
pub fn show(ui: &mut egui::Ui, many: &Many, file: &ScenarioFile, tuning: &Tuning) -> Option<Asked> {
    let mut asked = None;
    ui.horizontal(|ui| {
        for count in [400, 2000] {
            let button = egui::Button::new(format!("Run {count}"));
            if ui.add_enabled(!many.running(), button).clicked() {
                asked = Some(Asked::Run(count));
            }
        }
        let cancel = egui::Button::new("Cancel");
        if ui.add_enabled(many.running(), cancel).clicked() {
            asked = Some(Asked::Cancel);
        }
    });
    if let Some(job) = &many.job {
        // Each seed is two fights, one with the colours exchanged.
        let done = job.run.control.done.load(Ordering::Relaxed) / 2;
        let count = job.run.count;
        let bar = egui::ProgressBar::new(done as f32 / count.max(1) as f32)
            .text(format!("{done} of {count}"));
        ui.add(bar);
    }
    ui.label("Seeds, each fought as written and colours exchanged: Run 2000 is 4000 fights. The battle pauses and locks while it simulates; cancel to play.");
    ui.label("Uses the sliders and the editor as they are now, saved or not.");
    if let Some(why) = &many.error {
        ui.colored_label(egui::Color32::RED, why);
    }
    let Some((run, report)) = many.result() else {
        return asked;
    };
    ui.separator();
    let stale = !many.is_of(file, tuning);
    let playable = !stale && run.file.player.is_some();
    if stale {
        ui.colored_label(
            AMBER,
            "The sliders or the editor changed since this run: run again to play one.",
        );
    } else if !playable {
        ui.colored_label(
            AMBER,
            "Nobody is yours in this scenario: Play one only watches.",
        );
    }
    ui.strong(headline(run, report));
    grid(ui, "wins", &wins(report));
    ui.horizontal_wrapped(|ui| {
        ui.strong("Play one");
        let picks = &report.picks;
        let offered: [(&str, Option<Pick>); 4] = [
            ("closest", picks.closest),
            ("shortest", picks.shortest),
            ("longest", picks.longest),
            ("upset", picks.upset),
        ];
        for (name, pick) in offered {
            let button = egui::Button::new(name);
            let enabled = !stale && pick.is_some();
            if ui.add_enabled(enabled, button).clicked()
                && let Some(Pick { seed, .. }) = pick
            {
                let watch = !playable;
                asked = Some(Asked::Load { seed, watch });
            }
        }
    });
    ui.separator();
    ui.strong("The whole battle");
    grid(ui, "battle", &numbers(report));
    egui::Grid::new("parties").striped(true).show(ui, |ui| {
        for heading in ["a fight", "points", "skill", "output", "return"] {
            ui.weak(heading);
        }
        ui.end_row();
        for row in parties(report) {
            for cell in row {
                ui.label(cell);
            }
            ui.end_row();
        }
    });
    ui.weak("Output: points of enemy taken down. Return: output for each point brought.");
    ui.separator();
    ui.strong(verdict(report));
    for anomaly in &report.odd {
        ui.label(anomaly_line(report, *anomaly));
        ui.horizontal(|ui| {
            let seed = anomaly.seed;
            ui.weak(format!("seed {seed}"));
            if ui
                .add_enabled(playable, egui::Button::new("play"))
                .clicked()
            {
                asked = Some(Asked::Load { seed, watch: false });
            }
            if ui.add_enabled(!stale, egui::Button::new("watch")).clicked() {
                asked = Some(Asked::Load { seed, watch: true });
            }
        });
    }
    for &unjudged in &report.unjudged {
        ui.colored_label(AMBER, not_judged(report, unjudged));
    }
    asked
}

const AMBER: egui::Color32 = egui::Color32::from_rgb(0xff, 0xc8, 0x5a);

fn grid(ui: &mut egui::Ui, id: &str, rows: &[(&str, String)]) {
    egui::Grid::new(id).show(ui, |ui| {
        for (name, value) in rows {
            ui.weak(*name);
            // A grid does not wrap unless told how wide a column may be.
            ui.scope(|ui| {
                ui.set_max_width(VALUE_WIDTH);
                ui.add(egui::Label::new(value).wrap());
            });
            ui.end_row();
        }
    });
}

fn headline(run: &Run, report: &Report) -> String {
    let name = &run.file.name;
    let fights = report.fights;
    match report.stopped {
        Some(Stopped::Cancelled) => {
            format!("{name}: cancelled after {fights} of {}", run.count)
        }
        _ => format!("{name}: {fights} fights"),
    }
}

/// The share of `of` with its 95% range, as percentages.
fn rate(hits: u32, of: u32) -> String {
    let Some((low, high)) = fight::wilson(hits, of) else {
        return "-".to_owned();
    };
    let share = 100.0 * f64::from(hits) / f64::from(of);
    format!("{share:.0}% ({:.0} to {:.0})", 100.0 * low, 100.0 * high)
}

fn per_cent(share: Option<f32>) -> String {
    share.map_or_else(|| "-".to_owned(), |s| format!("{:.0}%", 100.0 * s))
}

fn seconds(pick: Option<Pick>) -> String {
    pick.map_or_else(
        || "-".to_owned(),
        |p| format!("{:.0}", p.steps as f32 / f32::from(STEPS_PER_SECOND)),
    )
}

fn wins(report: &Report) -> Vec<(&'static str, String)> {
    let [blue, red] = report.wins;
    let of = report.fights;
    vec![
        ("Blue wins", rate(blue, of)),
        ("Red wins", rate(red, of)),
        ("Draws", rate(report.draws, of)),
        ("  no blows 20 s", rate(report.no_blows, of)),
        ("  time up", rate(report.time_ups, of)),
        (
            "Length",
            format!(
                "{:.0} s ({} to {})",
                report.median_seconds,
                seconds(report.picks.shortest),
                seconds(report.picks.longest)
            ),
        ),
    ]
}

/// How even it was, and who did most.
fn numbers(report: &Report) -> Vec<(&'static str, String)> {
    let mut rows = vec![
        ("Winner has left", per_cent(report.winner_left)),
        (
            "Lead changes",
            format!("{:.1} a fight", report.lead_changes),
        ),
        (
            "Decided at",
            format!("{} of the way", per_cent(report.decided)),
        ),
    ];
    if let Some(c) = report.colours {
        rows.push((
            "Blue's army",
            format!(
                "wins {} as Blue, {} as Red, of {}",
                c.as_blue, c.as_red, c.fights
            ),
        ));
    }
    if let Some(top) = report.top {
        rows.push((
            "Best fighter",
            format!(
                "{:.1}x its side; 99 in 100 under {:.1}x",
                top.median, top.p99
            ),
        ));
    }
    if let Some((fighter, share, has_peer)) = report.most_best {
        let alone = if has_peer { "" } else { ", none like it" };
        rows.push((
            "Most often best",
            format!(
                "{}: {}{alone}",
                name_of(report, fighter),
                per_cent(Some(share))
            ),
        ));
    }
    rows
}

fn parties(report: &Report) -> Vec<[String; 5]> {
    let row = |name: String, party: &Party| {
        [
            name,
            format!("{:.1}", party.points),
            format!("{:.2}", party.skill),
            format!("{:.1}", party.output),
            party
                .returned()
                .map_or_else(|| "-".to_owned(), |r| format!("{r:.2}")),
        ]
    };
    let [blue, red] = &report.sides;
    let mut rows = vec![row("Blue".to_owned(), blue), row("Red".to_owned(), red)];
    let groups = report.groups.iter();
    rows.extend(groups.map(|(group, party)| row(format!("group {group}"), party)));
    let levels = report.levels.iter();
    rows.extend(levels.map(|(level, party)| row(format!("level {level}"), party)));
    rows
}

/// What heads the list of odd things. A check not made is never "nothing".
fn verdict(report: &Report) -> String {
    match (report.odd.len(), report.unjudged.is_empty()) {
        (0, true) => "Odd: nothing".to_owned(),
        (0, false) => "Odd: nothing in what was judged".to_owned(),
        (found, _) => format!("Odd: {found}"),
    }
}

/// By group and place within it counted from 1, as the editor counts.
fn name_of(report: &Report, fighter: FighterId) -> String {
    let id = fighter.0;
    let Some(place) = report.places.iter().find(|p| p.id == fighter) else {
        return format!("fighter {id}");
    };
    let group = &place.group;
    let nth = report
        .places
        .iter()
        .filter(|p| p.group == *group && p.id.0 <= id)
        .count();
    let of = if group.is_empty() {
        String::new()
    } else {
        format!(" of {group}")
    };
    format!(
        "fighter {nth}{of} ({:?}, level {})",
        place.side, place.level
    )
}

fn anomaly_line(report: &Report, anomaly: Anomaly) -> String {
    let of = report.fights;
    let what = match anomaly.odd {
        Odd::OftenBest { share, expected } => format!(
            "best of those like it in {} of fights; by chance {}",
            per_cent(Some(share)),
            per_cent(Some(expected))
        ),
        Odd::Standout {
            ratio,
            fence,
            fights,
        } => format!(
            "far more than a best fighter usually does in {fights} of {of} fights: up to \
             {ratio:.1}x its side, where over {fence:.1}x is unusual"
        ),
        Odd::Return {
            level,
            returned,
            rest,
            reached,
        } => format!(
            "level {level} returns {returned:.2} for each point, the other levels {rest:.2}; \
             {} of what was there for it",
            per_cent(Some(reached))
        ),
        Odd::Untouched { fights } => format!("never in contact in {fights} of {of} fights"),
        Odd::Colour { favours } => format!("its army wins more when it is {favours:?}"),
        Odd::TimedOut { draw, fights } => {
            let why = if draw == Draw::NoBlows {
                "no blow for 20 s"
            } else {
                "time ran out"
            };
            format!("{fights} of {of} fights drawn, {why}; it did best in one")
        }
    };
    format!("{}: {what}", name_of(report, anomaly.fighter))
}

fn not_judged(report: &Report, unjudged: Unjudged) -> String {
    format!("Not judged: {}", unjudged.said(|p| name_of(report, p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two alike on each side, so that every check has something to compare.
    fn pairs() -> Result<ScenarioFile, String> {
        ScenarioFile::from_ron(
            "(version: 1, groups: [(id: \"a\", side: Blue, count: 2, at: (-3.0, 0.0)), \
             (id: \"b\", side: Red, count: 2, at: (3.0, 0.0))])",
        )
    }

    #[test]
    fn a_check_not_made_is_said_and_never_called_nothing() -> Result<(), String> {
        let few = battle::run(&pairs()?, &Tuning::default(), 1, 4, &Control::default());
        assert!(few.odd.is_empty() && !few.unjudged.is_empty());
        assert_eq!(verdict(&few), "Odd: nothing in what was judged");
        let said: Vec<String> = few.unjudged.iter().map(|&u| not_judged(&few, u)).collect();
        assert!(
            said.contains(&"Not judged: one place often being best: needs 30 fights".to_owned()),
            "{said:?}"
        );
        Ok(())
    }

    /// A finished run of `pairs`, and its report.
    fn finished(player: bool) -> Result<(Many, ScenarioFile, Report), String> {
        let mut file = pairs()?;
        if player {
            file.player = Some(sim::scenario_file::Slot {
                group: "a".to_owned(),
                slot: 0,
            });
        }
        let report = battle::run(&file, &Tuning::default(), 1, 4, &Control::default());
        let run = Run {
            file: file.clone(),
            tuning: Tuning::default(),
            count: 4,
            control: Arc::default(),
        };
        let mut many = Many::default();
        many.result = Some(Box::new((run, report.clone())));
        Ok((many, file, report))
    }

    type Drawn = (Option<Asked>, Vec<(String, egui::Pos2)>);

    /// The tab drawn once: what it asked for, and each text with where it is.
    fn draw(
        context: &egui::Context,
        many: &Many,
        file: &ScenarioFile,
        events: Vec<egui::Event>,
    ) -> Drawn {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 20_000.0));
        context.begin_pass(egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        });
        let mut asked = None;
        egui::Area::new(egui::Id::new("tab")).show(context, |ui| {
            ui.set_width(400.0);
            asked = show(ui, many, file, &Tuning::default());
        });
        let mut output = context.end_pass();
        output.textures_delta.clear();
        let texts = output.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                s.shape.visual_bounding_rect().center(),
            )),
            _ => None,
        });
        (asked, texts.collect())
    }

    fn click(many: &Many, file: &ScenarioFile, on: &str) -> Result<Option<Asked>, String> {
        let context = egui::Context::default();
        draw(&context, many, file, Vec::new());
        let (_, texts) = draw(&context, many, file, Vec::new());
        let pos = texts
            .iter()
            .find(|(text, _)| text == on)
            .ok_or("not drawn")?
            .1;
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let down = vec![egui::Event::PointerMoved(pos), button(true)];
        draw(&context, many, file, down);
        Ok(draw(&context, many, file, vec![button(false)]).0)
    }

    #[test]
    fn a_picked_fight_is_watched_when_nobody_is_yours() -> Result<(), String> {
        for player in [false, true] {
            let (many, file, report) = finished(player)?;
            let seed = report.picks.longest.ok_or("no pick")?.seed;
            let asked = click(&many, &file, "longest")?;
            let watch = !player;
            assert_eq!(asked, Some(Asked::Load { seed, watch }), "player: {player}");
        }
        Ok(())
    }

    #[test]
    fn every_anomaly_is_listed() -> Result<(), String> {
        let (mut many, file, _) = finished(true)?;
        let (_, report) = many.result.as_deref_mut().ok_or("no report")?;
        let odd = Anomaly {
            odd: Odd::Untouched { fights: 3 },
            fighter: FighterId(0),
            seed: 1,
        };
        report.odd = vec![odd; 30];
        let context = egui::Context::default();
        draw(&context, &many, &file, Vec::new());
        let (_, texts) = draw(&context, &many, &file, Vec::new());
        let listed = texts.iter().filter(|(text, _)| text == "watch").count();
        assert_eq!(listed, 30);
        Ok(())
    }

    #[test]
    fn a_fighter_is_named_as_the_editor_counts_him() -> Result<(), String> {
        let (_, _, report) = finished(false)?;
        let second = name_of(&report, FighterId(1));
        assert_eq!(second, "fighter 2 of a (Blue, level 1)");
        let other = name_of(&report, FighterId(2));
        assert_eq!(other, "fighter 1 of b (Red, level 1)");
        Ok(())
    }
}
