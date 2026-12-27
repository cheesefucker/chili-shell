//! The notifications of this computer on their way to the others, each with a small picture, so that
//! nothing is looked for there.

use std::{io::Cursor, sync::mpsc, time::Duration};

use base64::{Engine, prelude::BASE64_STANDARD};
use chili_ipc::link::{Deed, LinkAsk, Mark, Notice};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};

use super::{
    icons::{Finder, Picture, load, theme_name},
    notifications::{Note, Urgency},
};

/// What the others have to hear.
pub enum Afar {
    Note(Box<Note>),
    /// Only these are left; for one computer or for all.
    Living(Option<String>, Vec<Mark>),
    Deed(String, Mark, Deed),
}

/// Twice as large as it is drawn.
const SIZE: u32 = 88;
/// Nothing larger is read, whatever the other one sends.
const LARGEST: u32 = 256;
const LETTERS: usize = 512 * 1024;
/// One that changes all the time, like the progress of a copy, is told so seldom.
const REST: Duration = Duration::from_millis(60);

/// Speaks on a thread of its own, as pictures take time.
pub fn spawn(ask: impl Fn(LinkAsk) + Send + 'static) -> mpsc::Sender<Afar> {
    let (tell, told) = mpsc::channel::<Afar>();
    std::thread::Builder::new()
        .name("chili-mates".into())
        .spawn(move || {
            let mut finder = None;
            while let Ok(first) = told.recv() {
                std::thread::sleep(REST);
                let all: Vec<Afar> = std::iter::once(first).chain(told.try_iter()).collect();
                for word in latest(all) {
                    ask(match word {
                        Afar::Note(note) => LinkAsk::Notice { notice: pack(&note, finder.get_or_insert_with(|| Finder::new(&theme_name()))) },
                        Afar::Living(id, living) => LinkAsk::Living { id, living },
                        Afar::Deed(id, mark, done) => LinkAsk::Deed { id, mark, done },
                    });
                }
            }
        })
        .expect("a thread for the other computers");
    tell
}

/// Leaves out what has changed again already.
fn latest(all: Vec<Afar>) -> Vec<Afar> {
    let ids: Vec<Option<u32>> = all.iter().map(|a| if let Afar::Note(note) = a { Some(note.id) } else { None }).collect();
    all.into_iter().enumerate().filter(|(i, _)| ids[*i].is_none() || !ids[i + 1..].contains(&ids[*i])).map(|(_, a)| a).collect()
}

fn pack(note: &Note, finder: &Finder) -> Notice {
    let named = || {
        let name = if note.image_path.is_empty() { note.icon.trim_start_matches("file://") } else { &note.image_path };
        (!name.is_empty()).then(|| finder.find(name, SIZE)).flatten().and_then(|path| load(&path, SIZE))
    };
    let picture = match &note.image {
        Some(image) => letters(image),
        None => named().as_ref().and_then(letters),
    };
    Notice {
        mark: note.mark(),
        app: note.app.clone(),
        title: note.summary.clone(),
        body: note.body.clone(),
        picture,
        actions: note.actions.clone(),
        urgent: note.urgency == Urgency::Critical,
        timeout: note.timeout,
        transient: note.transient,
        resident: note.resident,
        reply: note.reply.clone(),
        again: note.replaced,
    }
}

/// A picture as a small PNG in letters.
fn letters(picture: &Picture) -> Option<String> {
    let plain = picture.pixels.as_chunks::<4>().0.iter().flat_map(|&[b, g, r, a]| {
        let full = |c: u8| (u32::from(c) * 255 / u32::from(a.max(1))).min(255) as u8;
        [full(r), full(g), full(b), a]
    });
    let mut image = image::DynamicImage::ImageRgba8(RgbaImage::from_raw(picture.width, picture.height, plain.collect())?);
    if image.width().max(image.height()) > SIZE {
        image = image.thumbnail(SIZE, SIZE);
    }
    let mut bytes = Vec::new();
    image.to_rgba8().write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).ok()?;
    Some(BASE64_STANDARD.encode(bytes))
}

/// And back.
pub fn picture(letters: &str) -> Option<Picture> {
    if letters.len() > LETTERS {
        return None;
    }
    let bytes = BASE64_STANDARD.decode(letters).ok()?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(LARGEST), Some(LARGEST));
    reader.limits(limits);
    let image = reader.decode().ok()?.to_rgba8();
    let pixels = image.pixels().flat_map(|p| {
        let [r, g, b, a] = p.0;
        let less = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
        [less(b), less(g), less(r), a]
    });
    Some(Picture { width: image.width(), height: image.height(), pixels: pixels.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_comes_there_small_and_with_its_colours() {
        let sent = Picture { width: 200, height: 100, pixels: [10, 20, 200, 255].repeat(200 * 100) };
        let got = picture(&letters(&sent).unwrap()).unwrap();
        assert_eq!((got.width, got.height), (88, 44));
        assert_eq!(got.pixels[..4], [10, 20, 200, 255]);
        assert!(picture("not a picture").is_none());
    }

    #[test]
    fn a_picture_that_is_too_large_is_not_read() {
        let mut bytes = Vec::new();
        RgbaImage::new(300, 10).write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).unwrap();
        assert!(picture(&BASE64_STANDARD.encode(bytes)).is_none());
    }
}
