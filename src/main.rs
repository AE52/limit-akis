use std::error::Error;

use limit_akis::{host, import, install, mcp, os, run::{self, Why}, server::Panel, store};

fn main() {
    os::init();
    if let Err(e) = go() {
        eprintln!("Hata: {e}");
        std::process::exit(1);
    }
}

fn go() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        // Chrome, eklentimiz için başlattı; Windows'ta arkasına pencere numarası ekler.
        [host::ORIGIN, ..] => {
            os::root_from_exe();
            host::serve()?;
        }
        ["panel"] => {
            let p = Panel::bind().map_err(|e| e.to_string())?;
            os::open(p.url().as_ref()).map_err(|e| format!("tarayıcı açılamadı ({e}); adresi görmek için: limit-akis panel --url"))?;
            println!("Panel tarayıcıda açıldı. Kapatmak için Ctrl+C.");
            p.serve();
        }
        ["panel", "--url"] => {
            let p = Panel::bind().map_err(|e| e.to_string())?;
            println!("{}", p.url());
            p.serve();
        }
        ["tetik"] | ["tetik", install::MARK] => run::trigger()?,
        ["olay", name] => run::detach(&["calistir", "--olay", name])?,
        ["mcp"] => {
            install::keep_healed();
            mcp::serve()?;
        }
        ["prompt"] => print!("{}", import::PROMPT),
        ["calistir", "--limit"] => run::execute(Why::Limit)?,
        ["calistir", "--olay", name] => run::execute(Why::Event(name))?,
        ["calistir", "--ajan", id] => run::execute(Why::Agent(id))?,
        ["calistir", "--saat", ref env @ ..] => {
            os::take_env(env);
            run::execute(Why::Clock)?;
        }
        ["calistir", id] => run::execute(Why::Manual(id))?,
        ["dur"] => if store::running() { store::ask_stop()? },
        ["kur"] => install::install(true)?,
        ["kaldir"] => install::install(false)?,
        _ => println!("Kullanım: limit-akis panel | mcp | prompt | olay AD | dur | kur | kaldir"),
    }
    Ok(())
}
