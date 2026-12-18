use std::io::IsTerminal;

fn main() {
    let env = rask::cli::Env {
        cwd: std::env::current_dir().expect("current directory is readable"),
        interactive: std::io::stdin().is_terminal() && std::io::stderr().is_terminal(),
    };
    std::process::exit(rask::cli::main_with(
        std::env::args().skip(1).collect(),
        &env,
    ));
}
