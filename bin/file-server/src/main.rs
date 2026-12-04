use std::process::ExitCode;

fn main() -> ExitCode {
    file_server::configure().run()
}
