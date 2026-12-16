use std::io::Write;
use std::process::ExitCode;

/// `stet FILE [--agent BLOCK] [--style NAME]`, `stet open FILE [--focus] [--style NAME]`,
/// `stet demo`, `stet skill [setup [--force]|status|remove|show]`,
/// `stet style [list|show NAME|path]`, `stet --version`, `stet --licenses`
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && (args[0] == "--version" || args[0] == "-V") {
        println!("stet {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.len() == 1 && args[0] == "--licenses" {
        // a reader that stops early (`| head`) is no failure
        let _ = std::io::stdout()
            .lock()
            .write_all(stet::licenses::NOTICES.as_bytes());
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|a| a == "open") {
        return open(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "demo") {
        return demo(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "skill") {
        return skill(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "style") {
        return style(&args[1..]);
    }
    let agent = std::env::var("STET_AGENT").ok();
    let args = match stet::cli::parse_args(args, agent) {
        Ok(args) => args,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    if stet::cli::is_org(&args.file) {
        eprintln!("stet: {}", stet::cli::NO_ORG);
        return ExitCode::FAILURE;
    }
    match stet::app::run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("stet: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `stet open FILE [--focus] [--style NAME]`: FILE in a pane beside this one (`$REX_BLOCK`).
fn open(args: &[String]) -> ExitCode {
    let stet = match std::env::current_exe() {
        Ok(stet) => stet,
        Err(e) => {
            eprintln!("stet open: cannot find stet itself: {e}");
            return ExitCode::FAILURE;
        }
    };
    let agent = std::env::var("REX_BLOCK").ok();
    match stet::open::open(
        args,
        agent.as_deref(),
        &stet::cache::cache_root(),
        &stet.to_string_lossy(),
        &stet::rex::Cli,
    ) {
        Ok(shown) => {
            println!("{shown}");
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("{}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

/// `stet demo`: the tour that comes with stet, in this pane.
fn demo(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("{}", stet::cli::USAGE);
        return ExitCode::from(2);
    }
    let file = match stet::demo::write(&stet::cache::cache_root()) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("stet demo: {e}");
            return ExitCode::FAILURE;
        }
    };
    let agent = std::env::var("STET_AGENT").ok().filter(|a| !a.is_empty());
    match stet::app::run(stet::cli::Args {
        file,
        agent,
        style: None,
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("stet: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `stet skill [setup [--force]|status|remove|show]`: the stet skill of the
/// agents found under `$HOME`.
fn skill(args: &[String]) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match stet::skill::skill(args, &stet::skill::Env::from_process(), &mut out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

/// `stet style [list|show NAME|path]`: the styles there are, one's source, and the
/// folder for the user's own.
fn style(args: &[String]) -> ExitCode {
    let mut out = std::io::stdout().lock();
    let env = std::env::var("STET_STYLE").ok();
    let dirs = stet::style::Dirs::from_env();
    match stet::style::command(args, &dirs, env.as_deref(), &mut out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}
