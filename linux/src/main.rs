//! Matrix rain for X11: `show` renders until input, `daemon` runs it over the i3lock screen.

mod atlas;
mod gpu;
mod rain;
mod x;

use std::ffi::c_int;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use x11_dl::xlib;

use crate::atlas::Atlas;
use crate::gpu::Gpu;
use crate::rain::Rain;
use crate::x::X;

const MESSAGES: &[&str] = &[
    "ALLTHENTICATE",
    "NO MORE PASSWORDS",
    "YOUR PHONE IS THE KEY",
    "FOLLOW THE WHITE RABBIT",
    "THERE'S A BETTER WAY TO LOGIN",
];
const INPUT_GRACE_SECONDS: f64 = 0.7;
const LOGO_ON_SECONDS: f64 = 32.0;
const LOGO_OFF_SECONDS: f64 = 12.0;
const LOGO_FIRST_SECONDS: f64 = 6.0;
const DAEMON_POLL: Duration = Duration::from_millis(200);

static STOP: AtomicBool = AtomicBool::new(false);

struct Args {
    mode: String,
    after: f64,
    blank_after: u32,
    parent: xlib::Window,
    duration: f64,
    font_size: u32,
    fps: u32,
    no_messages: bool,
    no_logo: bool,
}

const USAGE: &str = "usage: matrix-saver {show,daemon} [--after S] [--blank-after S] [--parent XID] \
[--duration S] [--font-size PX] [--fps N] [--no-messages] [--no-logo]

  --after S        daemon: idle seconds before rain returns to a lock (10)
  --blank-after S  daemon: idle seconds before monitors power off, 0 never (3600)
  --parent XID     show: X window id to draw inside
  --duration S     show: run this many seconds and ignore input
  --font-size PX   glyph size in pixels (22)
  --fps N          frames per second (30)
  --no-messages    no logo or hidden words
  --no-logo        hidden words only, no logo";

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        mode: String::new(),
        after: 10.0,
        blank_after: 3600,
        parent: 0,
        duration: 0.0,
        font_size: 22,
        fps: 30,
        no_messages: false,
        no_logo: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        let bad = |name: &str| format!("bad value for {name}");
        match arg.as_str() {
            "show" | "daemon" if args.mode.is_empty() => args.mode = arg,
            "--after" => args.after = value(&arg)?.parse().map_err(|_| bad(&arg))?,
            "--blank-after" => args.blank_after = value(&arg)?.parse().map_err(|_| bad(&arg))?,
            "--parent" => args.parent = value(&arg)?.parse().map_err(|_| bad(&arg))?,
            "--duration" => args.duration = value(&arg)?.parse().map_err(|_| bad(&arg))?,
            "--font-size" => args.font_size = value(&arg)?.parse().map_err(|_| bad(&arg))?,
            "--fps" => args.fps = value(&arg)?.parse::<u32>().map_err(|_| bad(&arg))?.max(1),
            "--no-messages" => args.no_messages = true,
            "--no-logo" => args.no_logo = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    if args.mode.is_empty() {
        return Err("missing mode".into());
    }
    Ok(args)
}

extern "C" fn on_signal(_: c_int) {
    STOP.store(true, Ordering::SeqCst);
}

// i3lock exiting destroys its window and ours with it; the next request then fails with BadWindow.
unsafe extern "C" fn on_x_error(_: *mut xlib::Display, _: *mut xlib::XErrorEvent) -> c_int {
    STOP.store(true, Ordering::SeqCst);
    0
}

unsafe extern "C" fn on_x_io_error(_: *mut xlib::Display) -> c_int {
    std::process::exit(0);
}

fn install_signals() {
    for sig in [libc::SIGTERM, libc::SIGINT] {
        unsafe { libc::signal(sig, on_signal as extern "C" fn(c_int) as libc::sighandler_t) };
    }
}

fn show(args: &Args) -> Result<(), String> {
    let mut x = X::open()?;
    unsafe {
        (x.xlib.XSetErrorHandler)(Some(on_x_error));
        (x.xlib.XSetIOErrorHandler)(Some(on_x_io_error));
    }
    let rain_chars: Vec<char> = (0xFF66..0xFF9E).filter_map(char::from_u32).chain("0123456789Z:.=*+-<>|".chars()).collect();
    let mut chars = rain_chars.clone();
    for ch in MESSAGES.iter().flat_map(|m| m.chars()) {
        if ch != ' ' && !chars.contains(&ch) {
            chars.push(ch);
        }
    }
    let atlas = Atlas::new(chars, args.font_size)?;
    let messages: Vec<Vec<Option<u8>>> = if args.no_messages {
        Vec::new()
    } else {
        MESSAGES.iter().map(|m| m.chars().map(|c| atlas.index(c)).collect()).collect()
    };
    let logo = !(args.no_messages || args.no_logo);
    let monitors = x.monitors()?;
    let parent = (args.parent != 0).then_some(args.parent);
    let gpu = Gpu::new(&x, &monitors, parent, &atlas)?;
    let cell = (atlas.cell_w, atlas.cell_h);
    let mut rains: Vec<Rain> = monitors
        .iter()
        .map(|m| Rain::new(m.width, m.height, cell, rain_chars.len(), messages.clone(), logo))
        .collect();

    // One logo across all monitors: the screen showing it, the one that showed it last, seconds to the next change.
    let (mut logo_on, mut logo_prev, mut logo_next): (Option<usize>, Option<usize>, f64) = (None, None, LOGO_FIRST_SECONDS);
    let frame = Duration::from_secs_f64(1.0 / f64::from(args.fps));
    let started = Instant::now();
    let (mut last, mut deadline) = (started, started);
    let mut event: xlib::XEvent = unsafe { std::mem::zeroed() };
    while !STOP.load(Ordering::SeqCst) {
        unsafe {
            while (x.xlib.XPending)(x.display) > 0 {
                (x.xlib.XNextEvent)(x.display, &mut event);
            }
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f64().min(0.1);
        last = now;
        let elapsed = (now - started).as_secs_f64();
        if args.duration > 0.0 {
            if elapsed >= args.duration {
                break;
            }
        } else if x.idle_seconds() < elapsed - INPUT_GRACE_SECONDS {
            break;
        }
        if logo {
            logo_next -= dt;
            if logo_next <= 0.0 {
                if let Some(on) = logo_on.take() {
                    rains[on].stop_logo();
                    logo_prev = Some(on);
                    logo_next = LOGO_OFF_SECONDS;
                } else {
                    let choices: Vec<usize> = (0..rains.len()).filter(|&i| Some(i) != logo_prev).collect();
                    let pick = if choices.is_empty() { 0 } else { choices[fastrand::usize(..choices.len())] };
                    rains[pick].start_logo();
                    logo_on = Some(pick);
                    logo_next = LOGO_ON_SECONDS;
                }
            }
        }
        for (i, rain) in rains.iter_mut().enumerate() {
            rain.step(dt);
            gpu.draw(i, &rain.cells, rain.cols, rain.rows)?;
        }
        deadline += frame;
        let now = Instant::now();
        if deadline > now {
            std::thread::sleep(deadline - now);
        } else {
            deadline = now;
        }
    }
    drop(gpu);
    unsafe { (x.xlib.XCloseDisplay)(x.display) };
    Ok(())
}

fn stop(child: &mut Child) {
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
    let _ = child.wait();
}

fn daemon(args: &Args) -> Result<(), String> {
    let mut x = X::open()?;
    let blank = args.blank_after.to_string();
    // noblank+noexpose: the server's own saver still fires (xss-lock locks on it) but draws nothing.
    for settings in [&["s", "noblank"][..], &["s", "noexpose"], &["dpms", &blank, &blank, &blank]] {
        let _ = Command::new("xset").args(settings).status();
    }
    let exe = std::env::args().next().ok_or("no argv[0]")?;
    let mut base = vec!["show".to_string(), "--font-size".into(), args.font_size.to_string(), "--fps".into(), args.fps.to_string()];
    base.extend([("--no-messages", args.no_messages), ("--no-logo", args.no_logo)].iter().filter(|f| f.1).map(|f| f.0.to_string()));
    let (mut saver, mut parent, mut covered, mut started): (Option<Child>, Option<xlib::Window>, Option<xlib::Window>, Instant) =
        (None, None, None, Instant::now());
    let mut locked = x.watch_lock();
    while !STOP.load(Ordering::SeqCst) {
        std::thread::sleep(DAEMON_POLL);
        locked = x.follow_lock(locked);
        if let Some(child) = saver.as_mut() {
            if child.try_wait().ok().flatten().is_some() {
                println!("rain ended after {:.0}s", started.elapsed().as_secs_f64());
                saver = None;
            } else if locked != parent || !x.monitors_on() {
                stop(child);
                println!("rain stopped after {:.0}s", started.elapsed().as_secs_f64());
                saver = None;
            }
        }
        if locked.is_none() {
            // X hands the next i3lock the same window id, so the id alone cannot tell two locks apart.
            covered = None;
        }
        let Some(window) = locked else { continue };
        let new_lock = covered != Some(window);
        if saver.is_none() && x.monitors_on() && (new_lock || x.idle_seconds() >= args.after) {
            let child = Command::new(&exe).args(&base).args(["--parent", &window.to_string()]).spawn();
            match child {
                Ok(child) => saver = Some(child),
                Err(e) => eprintln!("matrix-saver: cannot start rain: {e}"),
            }
            (parent, covered, started) = (Some(window), Some(window), Instant::now());
            println!("rain started on lock window {window:#x}, idle {:.0}s", x.idle_seconds());
        }
    }
    if let Some(child) = saver.as_mut() {
        stop(child);
    }
    Ok(())
}

fn main() {
    let args = parse_args().unwrap_or_else(|e| {
        eprintln!("matrix-saver: {e}\n{USAGE}");
        std::process::exit(2);
    });
    install_signals();
    let result = if args.mode == "show" { show(&args) } else { daemon(&args) };
    if let Err(e) = result {
        eprintln!("matrix-saver: {e}");
        std::process::exit(1);
    }
}
