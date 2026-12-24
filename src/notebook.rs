use super::*;
use crate::lang::pick;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Task {
    pub text: String,
    pub done: bool,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Note {
    pub body: String,
    pub tasks: Vec<Task>,
    pub draft: String,
    pub pinned: bool,
    pub checklist: bool,
}
impl Note {
    pub fn title(&self) -> &str {
        self.body
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .or_else(|| self.tasks.first().map(|t| t.text.as_str()))
            .unwrap_or_else(|| pick("未命名笔记", "Untitled"))
    }
    pub fn progress(&self) -> String {
        let n = self.tasks.len();
        if n == 0 {
            String::new()
        } else {
            format!("{}/{}", self.tasks.iter().filter(|t| t.done).count(), n)
        }
    }
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Book {
    pub notes: Vec<Note>,
    pub current: usize,
    pub top: bool,
    pub width: i32,
    pub height: i32,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            notes: vec![Note::default()],
            current: 0,
            top: true,
            width: WIDTH,
            height: HEIGHT,
        }
    }
}
impl Book {
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path.with_extension("json")) {
            Ok(bytes) => {
                let b: Self = serde_json::from_slice(&bytes)?;
                if b.current >= b.notes.len() {
                    return Err(io::Error::other("Invalid notebook"));
                }
                Ok(b)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut b = Self::default();
                match fs::read_to_string(path) {
                    Ok(old) => b.notes[0].body = old,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
                Ok(b)
            }
            Err(e) => Err(e),
        }
    }
    pub fn store(&self, path: &Path) -> io::Result<()> {
        write_note(&path.with_extension("json"), &serde_json::to_string(self)?)
    }
    pub fn note(&self) -> &Note {
        &self.notes[self.current]
    }
    pub fn active(&mut self) -> &mut Note {
        &mut self.notes[self.current]
    }
    pub fn insert(&mut self) {
        self.notes.insert(0, Note::default());
        self.current = 0;
    }
    pub fn delete(&mut self, i: usize) {
        self.notes.remove(i);
        if self.notes.is_empty() {
            self.insert();
        } else if self.current > i {
            self.current -= 1;
        } else {
            self.current = self.current.min(self.notes.len() - 1);
        }
    }
    pub fn order(&self) -> Vec<usize> {
        let mut ids: Vec<_> = (0..self.notes.len()).collect();
        ids.sort_by_key(|&i| !self.notes[i].pinned);
        ids
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Hit {
    List,
    New,
    Top,
    Close,
    Body,
    Tasks,
    Open(usize),
    Pin(usize),
    Delete(usize),
    Check(usize),
    Edit(usize),
    Remove(usize),
    Submit,
    Resize,
}
pub(crate) type Zone = (i32, i32, i32, i32, Hit);
pub(crate) struct View<'a> {
    pub book: &'a Book,
    pub list: bool,
    pub offset: usize,
    pub editing: Option<usize>,
    pub hot: Option<Hit>,
}
impl View<'_> {
    pub fn rows(&self) -> usize {
        let available = self.book.height - if self.list { 88 } else { 148 };
        (available / 36).max(1) as usize
    }
    pub fn max_scroll(&self) -> usize {
        (if self.list {
            self.book.notes.len()
        } else {
            self.book.note().tasks.len()
        })
        .saturating_sub(self.rows())
    }
}
#[test]
fn migration_and_multi_note() {
    let file = std::env::temp_dir().join(format!("wd-old-{}.txt", std::process::id()));
    fs::write(&file, "旧笔记 🌊").unwrap();
    let mut b = Book::load(&file).unwrap();
    b.active().pinned = true;
    b.insert();
    b.active().tasks.push(Task {
        text: "牛奶".into(),
        done: true,
    });
    assert_eq!(b.order(), vec![1, 0]);
    assert_eq!(b.note().progress(), "1/1");
    b.width = 478;
    b.top = false;
    b.store(&file).unwrap();
    let mut b = Book::load(&file).unwrap();
    assert_eq!(b.width, 478);
    assert!(!b.top);
    assert_eq!(b.note().title(), "牛奶");
    b.delete(0);
    assert_eq!(b.note().body, "旧笔记 🌊");
    b.delete(0);
    assert!(b.note().body.is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "旧笔记 🌊");
    fs::remove_file(file.with_extension("json")).unwrap();
    fs::remove_file(file).unwrap();
}
