use std::error::Error;
use std::process::Command;

use limit_akis::{install, run, server::Panel, store};

fn main() {
    if let Err(e) = go() {
        eprintln!("Hata: {e}");
        std::process::exit(1);
    }
}

fn go() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["panel"] => {
            let p = Panel::bind().map_err(|e| e.to_string())?;
            Command::new("/usr/bin/open").arg(p.url()).status()?;
            println!("Panel tarayıcıda açıldı. Kapatmak için Ctrl+C.");
            p.serve();
        }
        ["panel", "--url"] => {
            let p = Panel::bind().map_err(|e| e.to_string())?;
            println!("{}", p.url());
            p.serve();
        }
        ["tetik"] => run::trigger()?,
        ["calistir"] => run::execute(None)?,
        ["calistir", id] => run::execute(Some(id))?,
        ["dur"] => if store::running() { store::ask_stop()? },
        ["kur"] => install::install(true)?,
        ["kaldir"] => install::install(false)?,
        _ => println!("Kullanım: limit-akis panel | dur | kur | kaldir"),
    }
    Ok(())
}
