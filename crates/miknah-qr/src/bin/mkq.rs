use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [said] = args.as_slice() else {
        eprintln!("E_ARGS\nmkq <文字>");
        return ExitCode::from(2);
    };
    match miknah_qr::make(said.as_bytes()) {
        Ok(code) => {
            let rows: Vec<String> = code.modules.iter().map(|r| format!("\"{}\"", r.iter().map(|x| if *x { '1' } else { '0' }).collect::<String>())).collect();
            println!("{{\"mask\":{},\"ok\":true,\"rows\":[{}],\"version\":{}}}", code.mask, rows.join(","), code.version);
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{{\"ok\":false,\"why\":\"{e:?}\"}}");
            ExitCode::from(1)
        }
    }
}
