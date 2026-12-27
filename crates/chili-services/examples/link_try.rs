use std::{io::BufRead, sync::Arc};

use chili_services::{config::Config, hub::Hub, link::Link};

fn main() {
    let config = Config::load(std::path::Path::new(&std::env::args().nth(1).unwrap())).unwrap();
    let hub = Arc::new(Hub::new(config));
    let link = Link::spawn(&hub);
    hub.listen(Box::new(|event| println!("{}", serde_json::to_string(&event).unwrap())));
    for line in std::io::stdin().lock().lines() {
        match serde_json::from_str(&line.unwrap()) {
            Ok(ask) => link.ask(ask).unwrap(),
            Err(error) => println!("BAD {error}"),
        }
    }
    std::thread::park();
}
