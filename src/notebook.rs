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
    pub modified: u64,
    pub name: String,
    pub tint: Option<u32>,
    pub body: String,
    pub tasks: Vec<Task>,
    pub draft: String,
    pub pinned: bool,
    pub checklist: bool,
}
impl Note {
    pub fn title(&self) -> &str {
        if !self.name.trim().is_empty() {
            return self.name.trim();
        }
        self.body
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .or_else(|| self.tasks.first().map(|t| t.text.as_str()))
            .unwrap_or_else(|| pick("未命名笔记", "Untitled"))
    }
    pub fn preview(&self) -> &str {
        self.body
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .nth(usize::from(self.name.trim().is_empty()))
            .unwrap_or("")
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
    #[serde(default)]
    pub todo: Note,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub grid: bool,
    pub notes: Vec<Note>,
    pub current: usize,
    pub top: bool,
    pub width: i32,
    pub height: i32,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            todo: Note::default(),
            collapsed: false,
            grid: false,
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
                let mut b: Self = serde_json::from_slice(&bytes)?;
                if b.current >= b.notes.len() {
                    return Err(io::Error::other("Invalid notebook"));
                }
                // Older versions stored a checklist inside each note. Move, never copy,
                // so loading a saved notebook twice cannot duplicate tasks.
                for n in &mut b.notes {
                    b.todo.tasks.append(&mut n.tasks);
                    if !n.draft.is_empty() {
                        if !b.todo.draft.is_empty() {
                            b.todo.draft.push_str("\r\n");
                        }
                        b.todo.draft.push_str(&std::mem::take(&mut n.draft));
                    }
                    n.checklist = false;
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
    pub fn search(&self, query: &str) -> Vec<usize> {
        let key = query.trim().to_lowercase();
        let mut ids = self.order();
        if !key.is_empty() {
            ids.retain(|&i| {
                self.notes[i].name.to_lowercase().contains(&key)
                    || self.notes[i].body.to_lowercase().contains(&key)
            });
        }
        ids
    }
    // Retain original task indices: editing and delete confirmation target storage, not rows.
    pub fn task_rows(&self) -> impl Iterator<Item = Option<usize>> + '_ {
        let tasks = &self.todo.tasks;
        let pending = tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.done)
            .map(|(i, _)| Some(i));
        let header = tasks.iter().any(|t| t.done).then_some(None);
        let done = tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.done)
            .map(|(i, _)| Some(i));
        pending
            .chain(header)
            .chain(done.take(if self.collapsed { 0 } else { usize::MAX }))
    }
    pub fn order(&self) -> Vec<usize> {
        let mut ids: Vec<_> = (0..self.notes.len()).collect();
        ids.sort_by_key(|&i| {
            (
                !self.notes[i].pinned,
                std::cmp::Reverse(self.notes[i].modified),
            )
        });
        ids
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Hit {
    List,
    Search,
    Clear,
    Fold,
    Grid(bool),
    Rename(usize),
    Shade(Option<u32>),
    Custom,
    Accept,
    Cancel,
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
    pub mark: (f32, f32),
    pub list: bool,
    pub renaming: Option<(usize, Option<u32>)>,
    pub results: Option<&'a [usize]>,
    pub offset: usize,
    pub editing: Option<usize>,
    pub hot: Option<Hit>,
    pub confirming: Option<Hit>,
}
impl View<'_> {
    pub fn columns(&self) -> usize {
        if self.list && self.book.grid {
            (self.book.width as usize - 20) / 164
        } else {
            1
        }
    }
    pub fn rows(&self) -> usize {
        let available = self.book.height - if self.list { 140 } else { 116 };
        (available
            / if self.list && self.book.grid {
                100
            } else if self.list {
                62
            } else {
                36
            })
        .max(1) as usize
    }
    pub fn max_scroll(&self) -> usize {
        (if self.list {
            self.results
                .map_or(self.book.notes.len(), |ids| ids.len())
                .div_ceil(self.columns())
        } else {
            self.book.task_rows().count()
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
    let b = Book::load(&file).unwrap();
    assert_eq!(b.width, 478);
    assert!(!b.top);
    assert_eq!(b.todo.title(), "牛奶");
    b.store(&file).unwrap();
    let mut b = Book::load(&file).unwrap();
    assert_eq!(b.todo.progress(), "1/1");
    b.delete(0);
    assert_eq!(b.note().body, "旧笔记 🌊");
    assert_eq!(b.todo.progress(), "1/1");
    b.delete(0);
    assert!(b.note().body.is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "旧笔记 🌊");
    fs::remove_file(file.with_extension("json")).unwrap();
    fs::remove_file(file).unwrap();
}

#[test]
fn filtered_notes_and_task_groups() {
    let mut b = Book::default();
    b.active().body = "标题\r\nTest 正文".into();
    b.insert();
    b.active().body = "另一个".into();
    assert_eq!(b.search(" TEST "), vec![1]);
    assert_eq!(b.search("正文"), vec![1]);
    assert!(b.search("xyz").is_empty());
    for done in [true, false, true, false] {
        b.todo.tasks.push(Task {
            done,
            ..Default::default()
        });
    }
    assert_eq!(
        b.task_rows().collect::<Vec<_>>(),
        vec![Some(1), Some(3), None, Some(0), Some(2)]
    );
    b.collapsed = true;
    b.todo.tasks[0].done = false;
    assert_eq!(
        b.task_rows().collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(3), None]
    );
}
