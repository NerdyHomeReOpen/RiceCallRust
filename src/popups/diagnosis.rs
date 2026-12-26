//! The connection test. It plays a made-up run: nothing is sent over the network.

use std::fmt::Write;

use super::button;
use crate::{
    app::{App, Window, close},
    data::time,
    dom::{El, div, icon},
    i18n::t,
};

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Pending,
    Active,
    Completed,
}

struct Hop {
    host: &'static str,
    loss: u32,
    best: f32,
    worst: f32,
    average: f32,
}

const fn hop(host: &'static str, loss: u32, best: f32, worst: f32, average: f32) -> Hop {
    Hop { host, loss, best, worst, average }
}

struct Target {
    host: &'static str,
    address: &'static str,
    hops: &'static [Hop],
}

const SERVICE: Target = Target {
    host: "service.example",
    address: "192.0.2.10",
    hops: &[
        hop("192.168.1.1", 0, 1.2, 3.8, 1.9),
        hop("198.51.100.1", 0, 6.1, 11.4, 7.7),
        hop("tpe-core.example", 4, 8.3, 24.6, 10.2),
        hop("192.0.2.10", 0, 9.0, 15.1, 10.8),
    ],
};
const VOICE: Target = Target {
    host: "192.0.2.20",
    address: "192.0.2.20",
    hops: &[hop("192.168.1.1", 0, 1.1, 2.9, 1.7), hop("198.51.100.1", 0, 6.0, 9.8, 7.4), hop("192.0.2.20", 12, 9.4, 41.0, 13.5)],
};

const SERVICE_ROUNDS: usize = 3;
const VOICE_ROUNDS: usize = 5;

/// The state of a run some seconds after its start.
struct Run {
    steps: [Step; 4],
    /// Finished rounds of the current measurement.
    rounds: (usize, usize),
    lines: Vec<(f64, String)>,
    has_service: bool,
    has_voice: bool,
    is_done: bool,
}

impl Run {
    fn at(seconds: f64) -> Self {
        // When the initialization, the first measurement, the search for the voice server and the second measurement end.
        let service = 0.4 + SERVICE_ROUNDS as f64;
        let ends = [0.4, service, service + 0.6, service + 0.6 + VOICE_ROUNDS as f64];
        let mut from = 0.0;
        let steps = ends.map(|end| {
            let step = if seconds >= end { Step::Completed } else if seconds >= from { Step::Active } else { Step::Pending };
            from = end;
            step
        });
        let rounds = if seconds < ends[1] { ((seconds - ends[0]).max(0.0) as usize, SERVICE_ROUNDS) } else { ((seconds - ends[2]).max(0.0) as usize, VOICE_ROUNDS) };
        let mut lines = vec![
            (0.0, "Starting Network Diagnosis".to_owned()),
            (ends[0], format!("Starting diagnosis for: {}", SERVICE.host)),
            (ends[1], "--- Domain Diagnosis Completed ---".to_owned()),
            (ends[1], "Checking SFU Connection...".to_owned()),
            (ends[2], format!("SFU Connected: {}:40000", VOICE.host)),
            (ends[2], format!("Starting diagnosis for SFU: {}", VOICE.host)),
            (ends[3], t("diagnosis-finished")),
        ];
        lines.retain(|(at, _)| seconds >= *at);
        Self { steps, rounds, lines, has_service: seconds >= ends[0] + 1.0, has_voice: seconds >= ends[2] + 1.0, is_done: seconds >= ends[3] }
    }
}

/// The run of this window and the clock time of its start, if the user started one.
fn run(app: &App, window: &Window) -> Option<(Run, i64)> {
    let started = window.get("started");
    (started != 0).then(|| (Run::at(app.now - started as f64 / 1000.0), window.get("started-at")))
}

pub fn view(app: &App, window: &Window) -> El {
    let run = run(app, window);
    let is_testing = run.as_ref().is_some_and(|(run, _)| !run.is_done);
    let is_done = run.as_ref().is_some_and(|(run, _)| run.is_done);
    // The report opens by itself at the end, until the user goes back to the log.
    let is_report = match window.get("tab") {
        0 => is_done,
        tab => tab == 2,
    };
    let has_report = run.as_ref().is_some_and(|(run, _)| run.has_service);

    let tab = |key: &str, index: i64, has_dot: bool| {
        let is_open = is_report == (index == 2);
        div("flex gap-[6px] items-center py-[8px] px-[18px] -mb-px text-[11px] cursor-pointer border-b-2 hover:text-text-color-secondary")
            .class(if is_open { "font-semibold text-text-link border-b-text-link" } else { "text-text-color-quaternary border-b-transparent" })
            .text(t(key))
            .when(has_dot, |el| el.child(div("shrink-0 w-[6px] h-[6px] bg-status-success rounded-[3px]")))
            .click(move |app, _| app.win().set("tab", index))
    };
    let content = if is_report { report(run.as_ref().map(|(run, _)| run)) } else { log(run.as_ref()) };
    let off = "pointer-events-none opacity-50";
    div("popup-wrapper")
        .child(
            div("popup-body").child(
                div("flex flex-col gap-[14px] w-full h-full min-h-0 py-[16px] px-[20px] overflow-hidden")
                    .child(div("mb-[2px] text-[14px] font-semibold text-text-color").text(t("network-diagnosis")))
                    .child(steps(run.as_ref().map(|(run, _)| run)))
                    .child(div("flex shrink-0 mb-[10px] border-b border-border").child(tab("diagnosis-logs", 1, false)).child(tab("diagnosis-reports", 2, has_report)))
                    .child(div("flex flex-1 flex-col min-h-0 overflow-hidden").child(content)),
            ),
        )
        .child(
            div("popup-footer")
                .child(button("export-report", |app, _| export(app)).class("mr-auto").class_if(run.is_none() || is_testing, off))
                .child(
                    button(if is_testing { "testing" } else { "start-test" }, |app, _| {
                        let now = app.now;
                        let window = app.win();
                        window.set("started", ((now * 1000.0) as i64).max(1));
                        window.set("started-at", time::now());
                        window.set("tab", 0);
                    })
                    .class_if(is_testing, off),
                )
                .child(button("close", close)),
        )
}

fn steps(run: Option<&Run>) -> El {
    let steps = [("diagnosis-initialize", "FaNetworkWired"), ("diagnosis-api-ws-test", "FaCloud"), ("diagnosis-sfu-check", "FaServer"), ("diagnosis-sfu-test", "FaCheckCircle")];
    let box_ = div("flex shrink-0 gap-[4px] items-stretch justify-between py-[12px] px-[14px] mb-[4px] bg-popup-background border border-border rounded-[8px]");
    steps.into_iter().enumerate().fold(box_, |el, (index, (label, name))| {
        let step = run.map_or(Step::Pending, |run| run.steps[index]);
        let is_reached = step != Step::Pending;
        let color = match step {
            Step::Pending => "text-text-color-quaternary",
            Step::Active => "text-text-link",
            Step::Completed => "text-status-success",
        };
        let picture = if step == Step::Active { icon("FaSpinner", "w-[20px] h-[20px] animate-spin") } else { icon(name, "w-[20px] h-[20px]") };
        let rounds = run.filter(|_| step == Step::Active && index % 2 == 1).map(|run| run.rounds);
        let stage = div("relative flex flex-1 flex-col gap-[6px] items-center min-w-0")
            .class_if(!is_reached, "opacity-50")
            .child(div("flex items-center justify-center w-full min-h-[40px]").child(div("flex shrink-0 items-center justify-center w-[40px] h-[40px]").class(color).child(picture)))
            .child(
                div("max-w-full truncate text-[9px] font-semibold text-center").class(if is_reached { "text-text-color-secondary" } else { "text-text-color-quaternary" }).text(t(label)),
            )
            .children(rounds.map(|(done, all)| div("absolute bottom-[13px] shrink-0 text-[8px] text-text-link whitespace-nowrap").text(format!("{done}/{all}"))));
        el.child(stage).when(index < 3, |el| {
            let color = if step == Step::Completed { "text-status-success" } else { "text-border" };
            el.child(div("flex shrink-0 w-[24px] items-center justify-center").class(color).child(icon("FaArrowRight", "w-[11px] h-[11px]")))
        })
    })
}

fn log(run: Option<&(Run, i64)>) -> El {
    let box_ = div("flex flex-1 flex-col min-h-0 p-[12px] overflow-y-auto font-[monospace] text-[10px] text-text-color-secondary bg-popup-background border border-border rounded-[6px]");
    match run {
        None => box_.child(div("text-text-color-quaternary").text("Click \"Start Test\" to begin...")),
        Some((run, at)) => {
            box_.stick_to_bottom().children(run.lines.iter().map(|(after, line)| div("shrink-0 pb-[4px] mb-[4px] border-b border-border").text(log_line(*at + *after as i64, line))))
        }
    }
}

fn log_line(at: i64, line: &str) -> String {
    format!("[{}] {line}", time::clock(at))
}

fn report(run: Option<&Run>) -> El {
    let Some(run) = run.filter(|run| run.has_service) else {
        return div("flex flex-1 flex-col gap-[10px] items-center justify-center min-h-[120px] text-text-color-quaternary")
            .child(icon("FaSpinner", "w-[20px] h-[20px] animate-spin"))
            .child(div("").text(t("diagnosis-in-progress")));
    };
    let title = |name: &str, text: &str| div("flex shrink-0 gap-[8px] items-center mb-[10px] text-[10px] font-semibold text-text-color-tertiary").child(icon(name, "w-[10px] h-[10px]")).text(text);
    div("flex flex-1 flex-col min-h-0 overflow-y-auto rounded-[6px]")
        .child(title("FaCloud", "API / WEBSOCKET SERVER"))
        .child(table(&SERVICE))
        .when(run.has_voice, |el| el.child(title("FaServer", "SFU (VOICE/VIDEO) SERVER").class("mt-[18px]")).child(table(&VOICE)))
}

fn table(target: &Target) -> El {
    let row = |cells: [El; 6], is_last: bool| {
        let widths = ["w-[40px]", "flex-1 min-w-0", "w-[50px]", "w-[52px]", "w-[52px]", "w-[52px]"];
        div("flex").class_if(!is_last, "border-b border-border").children(cells.into_iter().zip(widths).map(|(cell, width)| div("shrink-0 py-[6px] px-[8px]").class(width).child(cell)))
    };
    let head = ["Hop", "Host", "Loss%", "Min", "Max", "Avg"].map(|text| div("text-text-color").text(text));
    let rows = target.hops.iter().enumerate().map(|(index, hop)| {
        let color = match hop.loss {
            0 => "text-status-success",
            1..=10 => "text-status-warning",
            _ => "text-text-warning",
        };
        let time = |value: f32| div("").text(format!("{value}ms"));
        let cells = [
            div("").text((index + 1).to_string()),
            div("truncate").title(hop.host).text(hop.host),
            div(color).text(format!("{}%", hop.loss)),
            time(hop.best),
            time(hop.worst),
            time(hop.average),
        ];
        row(cells, index + 1 == target.hops.len())
    });
    div("shrink-0 p-[12px] mb-[14px] bg-popup-background border border-border rounded-[8px]")
        .child(
            div("flex items-center justify-between pb-[6px] mb-[8px] text-[12px] font-semibold text-text-link border-b border-border")
                .child(div("").text(format!("Target: {}", target.host)))
                .child(div("text-[10px] font-normal text-text-color-quaternary").text(target.address)),
        )
        .child(div("flex flex-col text-[10px] text-text-color-secondary").child(row(head, false)).children(rows))
}

/// Saves the log and the tables as a text file where the user wants it.
fn export(app: &mut App) {
    let now = app.now;
    let window = app.win();
    let (run, at) = (Run::at(now - window.get("started") as f64 / 1000.0), window.get("started-at"));
    let Some(path) = rfd::FileDialog::new().set_file_name(format!("RiceCall_Diagnosis_{at}.txt")).save_file() else { return };
    if let Err(error) = std::fs::write(path, report_text(&run, at)) {
        app.open(super::Popup::dialog(super::DialogKind::Error, error.to_string()));
    }
}

fn report_text(run: &Run, at: i64) -> String {
    let mut text = format!("RiceCall Network Diagnosis Report\nGenerated: {}\n{}\n\n--- DIAGNOSIS LOGS ---\n", time::local(at), "=".repeat(42));
    for (after, line) in &run.lines {
        let _ = writeln!(text, "{}", log_line(at + *after as i64, line));
    }
    for (title, target) in [("API / WEBSOCKET SERVER REPORT", &SERVICE), ("SFU (VOICE/VIDEO) SERVER REPORT", &VOICE)] {
        let _ = writeln!(text, "\n--- {title} ---\nTarget: {} ({})\nHop | Host                 | Loss% | Min   | Max   | Avg", target.host, target.address);
        for (index, hop) in target.hops.iter().enumerate() {
            let [loss, best, worst] = [format!("{}%", hop.loss), format!("{}ms", hop.best), format!("{}ms", hop.worst)];
            let _ = writeln!(text, "{:<3} | {:<20} | {loss:<5} | {best:<5} | {worst:<5} | {}ms", index + 1, hop.host, hop.average);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_follow_each_other() {
        let run = Run::at(1.5);
        assert!(run.steps == [Step::Completed, Step::Active, Step::Pending, Step::Pending]);
        assert_eq!(run.rounds, (1, SERVICE_ROUNDS));
        assert!(!run.is_done && run.has_service && !run.has_voice);
        let run = Run::at(60.0);
        assert!(run.is_done && run.steps.iter().all(|step| *step == Step::Completed));
        assert_eq!(run.lines.len(), 7);
    }

    #[test]
    fn the_report_names_every_hop() {
        let text = report_text(&Run::at(60.0), 0);
        assert!(SERVICE.hops.iter().chain(VOICE.hops).all(|hop| text.contains(hop.host)));
    }
}
