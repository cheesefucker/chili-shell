//! Guesses the word that is typed, on a thread of its own: the lists of words tell what it may
//! be, and a small language model tells what fits the sentence. Without a model the most common
//! word is taken. The models come from Hugging Face, by the links in the settings.

use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    process::Command,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::words::{Near, Words, dressed};
use crate::system::lm::Lm;

/// The surest guess is shown only if it is as likely as this, and before the first letter as that.
const SURE: f32 = 0.35;
const SURE_NEXT: f32 = 0.2;
/// The lists know less, so there it is compared with fewer others.
const SURE_ALONE: f32 = 0.5;
/// How many words the model looks at.
const LOOKS: usize = 16;
/// How many more it weighs at once while nothing is typed, and how many in all.
const AHEAD: usize = 12;
const AHEAD_ALL: usize = 240;
/// The model is forgotten when nobody has typed for so long, and sooner without a keyboard.
const RESTS: Duration = Duration::from_secs(600);
const RESTS_HIDDEN: Duration = Duration::from_secs(60);
/// No model for a keyboard is larger.
const LARGEST: u64 = 1_500_000_000;

/// What was typed, and where.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ask {
    pub count: u64,
    pub language: String,
    /// What is before the word.
    pub before: String,
    pub word: String,
    /// The guess that is on the screen.
    pub shown: Option<String>,
}

pub enum Told {
    Word { count: u64, word: Option<String> },
    /// A model cannot be used, or has come.
    Note(String, bool),
}

enum Job {
    Ask(Ask),
    Learn(String, String),
    /// The keyboard has gone.
    Rest,
    /// The keyboard has come with this language, or the settings have changed: the models by
    /// language.
    Wake(String, Vec<(String, String)>),
    Fetched(String, Result<()>),
}

pub struct Guesser {
    jobs: Sender<Job>,
}

impl Guesser {
    pub fn start(tell: impl Fn(Told) + Send + 'static) -> Self {
        let (jobs, work) = channel();
        let own = jobs.clone();
        thread::spawn(move || Worker { jobs: own, tell, words: Words::default(), links: HashMap::new(), reader: None, refused: Vec::new(), fetching: Vec::new(), rests: RESTS }.run(&work));
        Self { jobs }
    }

    pub fn ask(&self, ask: Ask) {
        let _ = self.jobs.send(Job::Ask(ask));
    }

    pub fn learn(&self, language: &str, word: &str) {
        let _ = self.jobs.send(Job::Learn(language.to_owned(), word.to_owned()));
    }

    pub fn rest(&self) {
        let _ = self.jobs.send(Job::Rest);
    }

    pub fn wake(&self, language: &str, links: Vec<(String, String)>) {
        let _ = self.jobs.send(Job::Wake(language.to_owned(), links));
    }
}

/// A model, and the tokens of the words of the list by their place there.
struct Reader {
    lm: Lm,
    tokens: Vec<Vec<i32>>,
    /// Of a word of several tokens: how common it is among those with the same first one. That
    /// stands for the rest of it until it is weighed.
    parts: Vec<f32>,
    /// What the chances below are for.
    before: String,
    /// The chances of the words after it, by their place in the list.
    chances: Vec<Option<f32>>,
    /// The longer words by the chance of their beginning, the least first: they are weighed ahead.
    waiting: Vec<usize>,
}

impl Reader {
    fn new(lm: Lm, list: &[&str]) -> Self {
        let tokens: Vec<Vec<i32>> = list.iter().map(|word| lm.tokens(&format!(" {word}"))).collect();
        let common = |rank: usize| 1.0 / (rank as f32 + 5.0);
        let mut sums: HashMap<i32, f32> = HashMap::new();
        for (rank, tokens) in tokens.iter().enumerate() {
            *sums.entry(tokens.first().copied().unwrap_or(-1)).or_default() += common(rank);
        }
        let part = |(rank, tokens): (usize, &Vec<i32>)| (common(rank) / sums[&tokens.first().copied().unwrap_or(-1)]).ln();
        let parts = tokens.iter().enumerate().map(part).collect();
        Self { lm, tokens, parts, before: "\0".into(), chances: Vec::new(), waiting: Vec::new() }
    }

    /// Reads what is before the word, once for all its letters.
    fn read(&mut self, before: &str) -> Result<()> {
        let before = before.trim_end_matches(' ');
        if before == self.before {
            return Ok(());
        }
        let next = self.lm.read(before)?;
        let first = |tokens: &Vec<i32>| tokens.first().and_then(|id| next.get(*id as usize)).copied().unwrap_or(f32::NEG_INFINITY);
        // A word of one token is known already.
        self.chances = self.tokens.iter().map(|t| (t.len() <= 1).then(|| first(t))).collect();
        let mut long: Vec<(f32, usize)> =
            self.tokens.iter().enumerate().filter(|(_, t)| t.len() > 1).map(|(i, t)| (first(t) - (i as f32 + 5.0).ln() * 0.3, i)).collect();
        long.sort_by(|a, b| b.0.total_cmp(&a.0));
        long.truncate(AHEAD_ALL);
        self.waiting = long.into_iter().rev().map(|(_, i)| i).collect();
        self.before = before.to_owned();
        Ok(())
    }

    fn weigh(&mut self, ranks: &[usize]) -> Result<()> {
        let ranks: Vec<usize> = ranks.iter().copied().filter(|rank| self.chances[*rank].is_none()).collect();
        if ranks.is_empty() {
            return Ok(());
        }
        let words: Vec<&[i32]> = ranks.iter().map(|rank| self.tokens[*rank].as_slice()).collect();
        for (rank, chance) in ranks.iter().zip(self.lm.weigh(&words)?) {
            self.chances[*rank] = Some(chance);
        }
        Ok(())
    }

    /// Weighs some of the words that may come; returns whether there are more.
    fn ahead(&mut self) -> bool {
        let some = self.waiting.split_off(self.waiting.len().saturating_sub(AHEAD));
        !some.is_empty() && self.weigh(&some).is_ok()
    }
}

struct Worker<T> {
    jobs: Sender<Job>,
    tell: T,
    words: Words,
    links: HashMap<String, String>,
    /// The model of one language: two would take too much memory.
    reader: Option<(String, Reader)>,
    /// Languages with a model that cannot be used.
    refused: Vec<String>,
    fetching: Vec<String>,
    rests: Duration,
}

impl<T: Fn(Told)> Worker<T> {
    fn run(mut self, work: &Receiver<Job>) {
        let mut early = None;
        loop {
            let first = match early.take().map_or_else(|| work.recv_timeout(self.rests), Ok) {
                Ok(job) => job,
                Err(RecvTimeoutError::Timeout) => {
                    self.forget();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // Only what was typed last matters.
            let mut last = None;
            for job in std::iter::once(first).chain(std::iter::from_fn(|| work.try_recv().ok())) {
                match job {
                    Job::Ask(ask) => last = Some(ask),
                    Job::Learn(language, word) => self.words.learn(&language, &word),
                    Job::Rest => {
                        self.words.save();
                        self.rests = RESTS_HIDDEN;
                    }
                    Job::Wake(language, links) => {
                        self.rests = RESTS;
                        self.wake(links);
                        self.open(&language);
                    }
                    Job::Fetched(link, done) => self.fetched(&link, done),
                }
            }
            if let Some(mut ask) = last {
                self.open(&ask.language);
                let mut told = None;
                for exact in [false, true] {
                    // The first answer comes at once. The other one is better, if there is time.
                    if exact {
                        early = work.try_recv().ok();
                        if early.is_some() || self.reader.is_none() {
                            break;
                        }
                    }
                    let word = settled(self.guess(&ask, exact).map(|word| dressed(&word, &ask.word)), &ask);
                    if told.as_ref() != Some(&word) {
                        told = Some(word.clone());
                        (self.tell)(Told::Word { count: ask.count, word: word.clone() });
                    }
                    ask.shown = word;
                }
            }
            // Until the next letter there is time to look further.
            while early.is_none() {
                early = work.try_recv().ok();
                if early.is_none() && !self.reader.as_mut().is_some_and(|(_, reader)| reader.ahead()) {
                    break;
                }
            }
        }
    }

    fn forget(&mut self) {
        if self.reader.take().is_some() {
            // Or the memory would stay with the shell.
            unsafe { libc::malloc_trim(0) };
        }
    }

    /// Loads the models that are not here yet.
    fn wake(&mut self, links: Vec<(String, String)>) {
        let links: HashMap<String, String> = links.into_iter().filter(|(_, link)| !link.trim().is_empty()).collect();
        let old = std::mem::replace(&mut self.links, links);
        self.refused.retain(|language| old.get(language) == self.links.get(language));
        if self.reader.as_ref().is_some_and(|(language, _)| old.get(language) != self.links.get(language)) {
            self.forget();
        }
        for (language, link) in self.links.clone() {
            if self.refused.contains(&language) || self.fetching.contains(&link) {
                continue;
            }
            match Source::parse(&link) {
                Err(error) => self.refuse(&language, &format!("{error:#}")),
                Ok(source) if source.ready() => {}
                Ok(source) => {
                    self.fetching.push(link.clone());
                    (self.tell)(Told::Note(format!("The model {} is on its way", source.repo), true));
                    let jobs = self.jobs.clone();
                    thread::spawn(move || {
                        let done = source.fetch();
                        let _ = jobs.send(Job::Fetched(link, done));
                    });
                }
            }
        }
    }

    fn fetched(&mut self, link: &str, done: Result<()>) {
        self.fetching.retain(|l| l != link);
        match done {
            Ok(()) => (self.tell)(Told::Note(format!("The model {link} is ready"), true)),
            Err(error) => {
                let languages: Vec<String> = self.links.iter().filter(|(_, l)| *l == link).map(|(language, _)| language.clone()).collect();
                for language in languages {
                    self.refuse(&language, &format!("{error:#}"));
                }
            }
        }
    }

    /// Takes the model of a language, if it has one, in place of another.
    fn open(&mut self, language: &str) {
        if self.reader.as_ref().is_some_and(|(l, _)| l == language) || self.refused.iter().any(|l| l == language) {
            return;
        }
        let Some(source) = self.links.get(language).and_then(|link| Source::parse(link).ok()).filter(Source::ready) else { return };
        self.forget();
        let read = Lm::open(&source.dir()).map(|lm| Reader::new(lm, self.words.list(language)));
        match read {
            Ok(reader) => self.reader = Some((language.to_owned(), reader)),
            Err(error) => self.refuse(language, &format!("{error:#}")),
        }
    }

    fn refuse(&mut self, language: &str, why: &str) {
        log::warn!("no language model for {language}: {why}");
        self.refused.push(language.to_owned());
        (self.tell)(Told::Note(format!("No language model for {language}: {why}"), false));
    }

    fn guess(&mut self, ask: &Ask, exact: bool) -> Option<String> {
        if let Some((_, reader)) = self.reader.as_mut().filter(|(language, _)| *language == ask.language) {
            match fits(reader, &mut self.words, ask, exact) {
                Ok((word, sure)) => return word.filter(|_| sure >= if ask.word.is_empty() { SURE_NEXT } else { SURE }),
                Err(error) => log::warn!("the language model fails: {error:#}"),
            }
        }
        let (word, sure) = common(&mut self.words, ask);
        word.filter(|_| sure >= SURE_ALONE)
    }
}

/// A guess stays while it goes on with what is typed, until there is a surer one.
fn settled(word: Option<String>, ask: &Ask) -> Option<String> {
    word.or_else(|| ask.shown.clone().filter(|shown| !ask.word.is_empty() && shown.starts_with(&ask.word) && *shown != ask.word))
}

/// The best by its score and its part among the others; no word if the best is what was typed.
fn best(scores: Vec<(f32, String)>, typed: &str) -> (Option<String>, f32) {
    let Some((most, word)) = scores.iter().max_by(|a, b| a.0.total_cmp(&b.0)).cloned() else { return (None, 0.0) };
    let sum: f32 = scores.iter().map(|(score, _)| (score - most).exp()).sum();
    ((word != typed).then_some(word), 1.0 / sum)
}

/// What the lists alone take for the word.
fn common(words: &mut Words, ask: &Ask) -> (Option<String>, f32) {
    if ask.word.is_empty() {
        return (None, 0.0);
    }
    let typed = ask.word.to_lowercase();
    let mut near: Vec<(f32, String)> = words.near(&ask.language, &typed).into_iter().map(|near| (-near.alone(), near.word.into_owned())).collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0));
    near.truncate(LOOKS);
    best(near, &typed)
}

/// The word that fits what is before it, and how sure that is. Not `exact`, it takes the model only
/// for a new word, and guesses the ends of long ones.
fn fits(reader: &mut Reader, words: &mut Words, ask: &Ask, exact: bool) -> Result<(Option<String>, f32)> {
    let typed = ask.word.to_lowercase();
    reader.read(&ask.before)?;
    let mut near = words.near(&ask.language, &typed);
    if !typed.is_empty() && !near.iter().any(|n| n.word == typed) {
        // It may be a word nobody knows, and right as it is.
        near.push(Near { word: typed.clone().into(), rank: None, away: 0.0, times: 0 });
    }
    // Those that are not in the list are few, and their tokens are not known.
    let (listed, others): (Vec<Near>, Vec<Near>) = near.into_iter().partition(|near| near.rank.is_some());
    let next = reader.lm.read(reader.before.as_str())?;
    let first = |rank: usize| reader.tokens[rank].first().and_then(|id| next.get(*id as usize)).copied().unwrap_or(f32::NEG_INFINITY);
    let mut looked: Vec<(f32, usize, Near)> = listed
        .into_iter()
        .filter_map(|near| {
            let rank = near.rank?;
            Some((reader.chances[rank].unwrap_or_else(|| first(rank) + reader.parts[rank]), rank, near))
        })
        .collect();
    if looked.len() > LOOKS {
        looked.select_nth_unstable_by(LOOKS, |a, b| (b.0 - b.2.odd()).total_cmp(&(a.0 - a.2.odd())));
        looked.truncate(LOOKS);
    }
    let mut unknown: Vec<f32> = Vec::new();
    let tokens: Vec<Vec<i32>> = others.iter().map(|near| reader.lm.tokens(&format!(" {}", near.word))).collect();
    if !exact {
        // Pieces that make no known word follow each other rarely.
        let next = reader.lm.read(reader.before.as_str())?;
        unknown.extend(tokens.iter().map(|t| t.first().and_then(|id| next.get(*id as usize)).copied().unwrap_or(f32::NEG_INFINITY) - 4.0 * t.len().saturating_sub(1) as f32));
    } else {
        let ranks: Vec<usize> = looked.iter().map(|(_, rank, _)| *rank).collect();
        reader.weigh(&ranks)?;
        if !typed.is_empty() {
            unknown = reader.lm.weigh(&tokens.iter().map(Vec::as_slice).collect::<Vec<_>>())?;
        }
    }
    let mut scores: Vec<(f32, String)> = Vec::new();
    let mut most = f32::MIN;
    for (guess, rank, near) in looked {
        let chance = reader.chances[rank].unwrap_or(guess);
        most = most.max(chance);
        scores.push((chance - near.odd(), near.word.into_owned()));
    }
    if !typed.is_empty() {
        scores.extend(others.into_iter().zip(unknown).map(|(near, chance)| (chance - near.odd(), near.word.into_owned())));
    }
    let (word, sure) = best(scores, &typed);
    // Before the first letter the others are all the words there are.
    Ok((word, if typed.is_empty() { most.exp() } else { sure }))
}

/// A model on Hugging Face: `owner/name`, a link to it, or a link to one of its files.
#[derive(Debug, Clone, PartialEq)]
struct Source {
    repo: String,
    file: Option<String>,
}

impl Source {
    fn parse(link: &str) -> Result<Self> {
        let path = link.trim().trim_start_matches("https://").trim_start_matches("huggingface.co/").trim_start_matches("hf.co/");
        let path = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        let good = |part: &&str| !part.is_empty() && !part.starts_with('.') && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
        ensure!(parts.len() >= 2 && parts.iter().all(good), "{link:?} is not a link to a model on Hugging Face");
        let file = matches!(parts.get(2), Some(&"blob" | &"resolve")).then(|| parts[4.min(parts.len())..].join("/")).filter(|f| f.ends_with(".onnx"));
        Ok(Self { repo: format!("{}/{}", parts[0], parts[1]), file })
    }

    fn dir(&self) -> PathBuf {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let mut name = self.repo.replace('/', "--");
        if let Some(file) = &self.file {
            name = format!("{name}--{}", file.trim_end_matches(".onnx").replace('/', "--"));
        }
        data.join("chili-shell/models/words").join(name)
    }

    fn ready(&self) -> bool {
        self.dir().join("model.onnx").is_file()
    }

    /// The file of the network among those of the model: a whole one, in 8 bits if there is.
    fn pick(&self, files: &[(String, u64)]) -> Result<(String, u64)> {
        let whole = |name: &str| !files.iter().any(|(other, _)| other.strip_prefix(name).is_some_and(|rest| rest.starts_with(['_', '.'])));
        let find = |name: &str| files.iter().find(|(file, _)| file == name && whole(file)).cloned();
        if let Some(file) = &self.file {
            return find(file).with_context(|| format!("{} has no {file} in one piece", self.repo));
        }
        ["model_int8", "model_quantized", "model_uint8", "model"]
            .iter()
            .flat_map(|name| [format!("onnx/{name}.onnx"), format!("{name}.onnx")])
            .find_map(|name| find(&name))
            .with_context(|| format!("{} has no model in the ONNX format. Look for one by its name in onnx-community", self.repo))
    }

    fn fetch(&self) -> Result<()> {
        let about = curl(&["--max-time", "60", &format!("https://huggingface.co/api/models/{}?blobs=true", self.repo)])
            .with_context(|| format!("cannot find {} on Hugging Face", self.repo))?;
        let about: Value = serde_json::from_slice(&about)?;
        let files: Vec<(String, u64)> = about["siblings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f["rfilename"].as_str()?.to_owned(), f["size"].as_u64().unwrap_or(0))))
            .collect();
        let (network, size) = self.pick(&files)?;
        ensure!(size <= LARGEST, "{} is too large for a keyboard", self.repo);
        ensure!(files.iter().any(|(f, _)| f == "tokenizer.json"), "{} has no tokenizer.json", self.repo);
        let version = about["sha"].as_str().filter(|sha| sha.chars().all(|c| c.is_ascii_hexdigit())).unwrap_or("main");
        let dir = self.dir();
        fs::create_dir_all(&dir)?;
        // The network is the last: with it the model is whole.
        for (from, to) in [("tokenizer.json", "tokenizer.json"), (&network, "model.onnx")] {
            let part = dir.join(format!("{to}.part"));
            curl(&["--retry", "3", "-o", &part.to_string_lossy(), &format!("https://huggingface.co/{}/resolve/{version}/{from}", self.repo)])
                .with_context(|| format!("cannot load {from}"))?;
            let wanted = files.iter().find(|(f, _)| f == from).map_or(0, |(_, size)| *size);
            ensure!(wanted == 0 || part.metadata()?.len() == wanted, "{from} did not come whole");
            fs::rename(&part, dir.join(to))?;
        }
        Ok(())
    }
}

fn curl(args: &[&str]) -> Result<Vec<u8>> {
    let done = Command::new("curl").args(["-sSfL", "--proto", "=https", "--connect-timeout", "15"]).args(args).output().context("curl is not installed")?;
    ensure!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr).trim());
    Ok(done.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_to_models_are_read() {
        let repo = |link: &str| Source::parse(link).map(|s| (s.repo, s.file));
        let plain = ("onnx-community/gpt2-ONNX".to_owned(), None);
        for link in ["onnx-community/gpt2-ONNX", "https://huggingface.co/onnx-community/gpt2-ONNX/", "https://huggingface.co/onnx-community/gpt2-ONNX/tree/main?x=1"] {
            assert_eq!(repo(link).unwrap(), plain);
        }
        let file = repo("https://huggingface.co/a/b/blob/main/onnx/model_q4.onnx").unwrap();
        assert_eq!(file, ("a/b".into(), Some("onnx/model_q4.onnx".into())));
        for link in ["", "gpt2", "a/../b", "https://example.com/../../x", "a/b c"] {
            assert!(Source::parse(link).is_err(), "{link}");
        }
    }

    #[test]
    fn a_whole_file_in_eight_bits_is_taken() {
        let source = Source::parse("a/b").unwrap();
        let files = |names: &[&str]| names.iter().map(|n| ((*n).to_owned(), 1)).collect::<Vec<_>>();
        let pick = |names: &[&str]| source.pick(&files(names)).map(|(name, _)| name);
        assert_eq!(pick(&["onnx/model.onnx", "onnx/model_int8.onnx"]).unwrap(), "onnx/model_int8.onnx");
        assert_eq!(pick(&["onnx/model_int8.onnx", "onnx/model_int8.onnx_data", "onnx/model_uint8.onnx"]).unwrap(), "onnx/model_uint8.onnx");
        assert!(pick(&["model.safetensors"]).is_err());
    }

    #[test]
    fn the_lists_alone_guess_what_is_clear() {
        let mut words = Words::empty();
        let mut ask = |word: &str| common(&mut words, &Ask { language: "ru".into(), word: word.into(), ..Ask::default() });
        assert_eq!(ask("спасиб").0.as_deref(), Some("спасибо"));
        assert_eq!(ask("спасибо").0, None, "it is right as it is");
        assert_eq!(ask("").0, None);
    }

    #[test]
    fn a_guess_stays_while_it_fits() {
        let ask = |word: &str| Ask { word: word.into(), shown: Some("большое".into()), ..Ask::default() };
        assert_eq!(settled(None, &ask("боль")).as_deref(), Some("большое"));
        assert_eq!(settled(Some("больно".into()), &ask("боль")).as_deref(), Some("больно"));
        assert_eq!(settled(None, &ask("боле")), None);
        assert_eq!(settled(None, &ask("большое")), None);
    }

    /// Needs the models: `cargo test --release guesses_save -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn guesses_save_keys() {
        let ru = "привет, как у тебя дела|давай завтра встретимся после работы|я не вижу подсказки на клавиатуре|сделай так чтобы кнопка была больше|можешь посмотреть почему не работает звук|я уже дома, скоро буду готовить ужин|добавь тесты и проверь что всё собирается|мне кажется это плохая идея|во сколько ты сегодня освободишься|спасибо большое, ты очень помог|надо купить хлеб молоко и яйца|убери эту линию и сделай фон темнее|я думаю что лучше оставить как было|а можно сделать это быстрее|напиши когда приедешь домой|извини, не смог ответить раньше|почему после обновления всё сломалось|открой проект и найди там ошибку";
        let en = "can you check why the sound does not work|i will be home in about ten minutes|make the button bigger and change the color|thanks for your help, see you tomorrow|please fix this error and run the tests again|let me know when you are ready|what time does the meeting start today";
        for (language, link, text) in [("ru", "onnx-community/rugpt3small_based_on_gpt2-ONNX", ru), ("us", "onnx-community/SmolLM2-135M-ONNX", en)] {
            let mut words = Words::empty();
            let start = std::time::Instant::now();
            let lm = Lm::open(&Source::parse(link).unwrap().dir()).unwrap();
            let mut reader = Reader::new(lm, words.list(language));
            println!("{language} {link}: ready in {:?}", start.elapsed());
            for (model, exact) in [(false, false), (true, false), (true, true)] {
                let mut rows = Vec::new();
                let mut times = Vec::new();
                let (mut slips, mut right) = (0, 0);
                for line in text.split('|') {
                    for (at, word) in line.split(' ').scan(0, |at, w| { let from = *at; *at += w.len() + 1; Some((from, w.trim_end_matches(','))) }) {
                        let mut ask = |typed: &str| {
                            let ask = Ask { language: language.into(), before: line[..at].into(), word: typed.into(), ..Ask::default() };
                            // While the finger is on its way from the space.
                            reader.read(&ask.before).unwrap();
                            let start = std::time::Instant::now();
                            let found = if model { fits(&mut reader, &mut words, &ask, exact).unwrap() } else { common(&mut words, &ask) };
                            times.push(start.elapsed().as_micros() / 100);
                            found
                        };
                        let letters: Vec<char> = word.chars().collect();
                        rows.push((word, (0..letters.len()).map(|n| ask(&letters[..n].iter().collect::<String>())).collect::<Vec<_>>(), ask(word)));
                        if letters.len() >= 5 {
                            let mut slip = letters.clone();
                            slip.swap(2, 3);
                            if slip != letters {
                                slips += 1;
                                right += u32::from(ask(&slip.iter().collect::<String>()).0.as_deref() == Some(word));
                            }
                        }
                    }
                }
                times.sort_unstable();
                println!(" model {model}, exact {exact}: median {} ms, p90 {} ms, slips put right {right}/{slips}", times[times.len() / 2] as f32 / 10.0, times[times.len() * 9 / 10] as f32 / 10.0);
                for sure in [0.2, 0.35, 0.5, 0.7] {
                    let (mut all, mut saved, mut keys, mut shown, mut wrong) = (0, 0, 0, 0, 0);
                    for (word, found, _) in &rows {
                        let letters: Vec<char> = word.chars().collect();
                        all += letters.len() + 1;
                        let mut now = None;
                        for (n, (guess, how)) in found.iter().enumerate() {
                            let sure = if n == 0 { sure * 0.6 } else { sure };
                            let ask = Ask { word: letters[..n].iter().collect(), shown: now, ..Ask::default() };
                            now = settled(guess.clone().filter(|_| *how >= sure), &ask);
                            keys += 1;
                            if let Some(guess) = &now {
                                shown += 1;
                                if guess == word { saved += letters.len() - n; break; }
                                wrong += 1;
                            }
                        }
                    }
                    println!("  sure {sure}: saves {}%, shown at {}% of keys, wrong {}% of those", 100 * saved / all, 100 * shown / keys, 100 * wrong / shown.max(1));
                }
            }
        }
    }
}
