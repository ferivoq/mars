use std::io;
use std::io::BufRead;
use std::io::IsTerminal;
use std::io::Write;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use rustix::termios::QueueSelector;
use tokio::runtime;
use tokio::signal::unix::SignalKind;
use tokio::signal::unix::signal;

use super::style::Paint;
use super::style::Style;

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const FRAME: Duration = Duration::from_millis(100);
const SPINNER_MARGIN: usize = 8;
const USUAL_COLUMNS: u16 = 80;
const HIDE_CURSOR: &str = "\x1b[?25l";
const SHOW_CURSOR: &str = "\x1b[?25h";
const CLEAR_LINE: &str = "\r\x1b[K";
const CLEAR_LINE_ABOVE: &str = "\x1b[1A\x1b[K";

pub(super) enum Event {
    Answered(Vec<u8>),
    Interrupted,
    HelperSaid(String),
    HelperEnded,
}

pub(super) struct Terminal {
    events: Receiver<Event>,
    sender: Sender<Event>,
    frame: usize,
    next_frame: Instant,
}

#[must_use]
pub(super) fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

pub(super) fn print_lines(lines: &[String]) {
    let mut text = lines.join("\n");
    text.push('\n');
    print_if_open(&text);
}

pub(super) fn cursor_shown() {
    print_if_open(SHOW_CURSOR);
}

pub(super) fn password_line_cleared() {
    print_if_open(&format!("{HIDE_CURSOR}{CLEAR_LINE_ABOVE}"));
}

pub(super) fn spinner_cleared() {
    print_if_open(CLEAR_LINE);
}

fn print_if_open(text: &str) {
    let mut output = io::stdout().lock();
    output
        .write_all(text.as_bytes())
        .and_then(|()| output.flush())
        .ok();
}

impl Terminal {
    pub(super) fn taken() -> io::Result<Terminal> {
        let (sender, events) = mpsc::channel();
        interrupts_forwarded(sender.clone())?;
        print_if_open(HIDE_CURSOR);
        Ok(Terminal::hearing(events, sender))
    }

    fn hearing(events: Receiver<Event>, sender: Sender<Event>) -> Terminal {
        Terminal {
            events,
            sender,
            frame: 0,
            next_frame: Instant::now(),
        }
    }

    #[cfg(test)]
    pub(super) fn without_interrupts() -> Terminal {
        let (sender, events) = mpsc::channel();
        Terminal::hearing(events, sender)
    }

    #[must_use]
    pub(super) fn event_sender(&self) -> Sender<Event> {
        self.sender.clone()
    }

    #[must_use]
    pub(super) fn event_within_a_frame(&self) -> Option<Event> {
        self.events.recv_timeout(FRAME).ok()
    }

    pub(super) fn answer(&mut self, question: &str, hint: &str) -> Option<String> {
        rustix::termios::tcflush(io::stdin(), QueueSelector::IFlush).ok();
        let hint = Style::Colored.painted(Paint::Dim, hint);
        print_if_open(&format!("{SHOW_CURSOR}  {question} {hint} "));
        let line = self.line_typed();
        print_if_open(HIDE_CURSOR);
        if line.is_none() {
            print_if_open("\n");
        }
        line
    }

    fn line_typed(&self) -> Option<String> {
        let sender = self.event_sender();
        let reading = thread::Builder::new()
            .name("answer".to_string())
            .spawn(move || {
                let mut line = Vec::new();
                let read = io::stdin().lock().read_until(b'\n', &mut line);
                let typed = if read.is_ok() { line } else { Vec::new() };
                sender.send(Event::Answered(typed)).ok();
            });
        if let Err(error) = reading {
            log::warn!("reading the answer: {error}");
            return None;
        }
        loop {
            match self.events.recv() {
                Ok(Event::Answered(line)) => {
                    let was_entered = line.last() == Some(&b'\n');
                    return was_entered.then(|| String::from_utf8_lossy(&line).into_owned());
                }
                Ok(Event::Interrupted) | Err(mpsc::RecvError) => return None,
                Ok(Event::HelperSaid(_) | Event::HelperEnded) => {}
            }
        }
    }

    pub(super) fn spin(&mut self, title: &str, latest: &str) {
        let now = Instant::now();
        if now < self.next_frame {
            return;
        }
        self.next_frame = now + FRAME;
        let spinner = Style::Colored.painted(Paint::Cyan, SPINNER[self.frame]);
        self.frame = (self.frame + 1) % SPINNER.len();
        let room = columns().saturating_sub(title.chars().count() + SPINNER_MARGIN);
        let latest: String = latest.chars().take(room).collect();
        let latest = Style::Colored.painted(Paint::Dim, &latest);
        print_if_open(&format!("{CLEAR_LINE}  {spinner} {title}  {latest}"));
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        print_if_open(SHOW_CURSOR);
    }
}

fn columns() -> usize {
    let columns = rustix::termios::tcgetwinsize(io::stdout())
        .map(|size| size.ws_col)
        .ok()
        .filter(|columns| *columns > 0)
        .unwrap_or(USUAL_COLUMNS);
    usize::from(columns)
}

fn interrupts_forwarded(events: Sender<Event>) -> io::Result<()> {
    let runtime = runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let entered = runtime.enter();
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut quit = signal(SignalKind::quit())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut hangup = signal(SignalKind::hangup())?;
    drop(entered);
    thread::Builder::new()
        .name("interrupts".to_string())
        .spawn(move || {
            runtime.block_on(async {
                loop {
                    tokio::select! {
                        _ = interrupt.recv() => {}
                        _ = quit.recv() => {}
                        _ = terminate.recv() => {}
                        _ = hangup.recv() => {}
                    }
                    if events.send(Event::Interrupted).is_err() {
                        return;
                    }
                }
            });
        })
        .map(drop)
}
