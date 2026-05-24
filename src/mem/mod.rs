mod tests;

use std::collections::BTreeMap;
use std::fmt::{self, Display};

/// An in-memory filesystem. Conceptually a tree of `Node`s rooted at `root`.
///
/// We use a `BTreeMap` so iteration yields child names in alphabetical order,
/// which gives us a deterministic, sorted tree print "for free".
pub struct Filesystem {
    pub root: BTreeMap<String, Node>,
}

/// A node is either a file (a leaf storing payload bytes as a `String`) or a
/// directory (an interior node that maps a child name to another `Node`).
///
/// The definition is recursive: a `Directory` contains more `Node`s.
#[derive(Debug)]
pub enum Node {
    File(String),
    Directory(BTreeMap<String, Node>),
}

impl Filesystem {
    pub fn new() -> Self {
        Filesystem {
            root: BTreeMap::new(),
        }
    }
}

impl Default for Filesystem {
    fn default() -> Self {
        Self::new()
    }
}

impl Display for Filesystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "/")?;
        fmt_dir(&self.root, f, 1)
    }
}

// Helper: print a directory's children at `level` (root's children are level 1).
// Each level adds 3 spaces of indent before the `|-` connector.
fn fmt_dir(
    dir: &BTreeMap<String, Node>,
    f: &mut fmt::Formatter<'_>,
    level: usize,
) -> fmt::Result {
    let indent = " ".repeat(3 * (level - 1));
    for (name, node) in dir {
        match node {
            Node::File(_) => writeln!(f, "{}|- {}", indent, name)?,
            Node::Directory(children) => {
                writeln!(f, "{}|- {}/", indent, name)?;
                fmt_dir(children, f, level + 1)?;
            }
        }
    }
    Ok(())
}

/// Errors produced by filesystem operations.
#[derive(Debug)]
pub enum FsError {
    NotFound,
    NotAFile,
    NotADirectory,
    AlreadyExists,
}

/// A read/write handle to a file's contents. Borrows mutably from the
/// underlying `Node::File` so writes propagate back to the filesystem.
#[derive(Debug)]
pub struct FileHandle<'a> {
    contents: &'a mut String,
}

impl<'a> FileHandle<'a> {
    pub fn read(&self) -> &str {
        self.contents.as_str()
    }

    pub fn write(&mut self, data: String) {
        *self.contents = data;
    }
}

/// A handle to a directory. We store a mutable reference to the directory's
/// child map, which lets us create new nodes and traverse further.
#[derive(Debug)]
pub struct DirectoryHandle<'a>(pub &'a mut BTreeMap<String, Node>);

impl<'a> DirectoryHandle<'a> {
    /// Create a new file in this directory. Returns a `FileHandle` to the
    /// newly created file, or `AlreadyExists` if the name is taken.
    pub fn create(
        &mut self,
        name: String,
        contents: String,
    ) -> Result<FileHandle<'_>, FsError> {
        if self.0.contains_key(&name) {
            return Err(FsError::AlreadyExists);
        }
        self.0.insert(name.clone(), Node::File(contents));
        // We just inserted, so this lookup cannot fail.
        match self.0.get_mut(&name).expect("just inserted") {
            Node::File(s) => Ok(FileHandle { contents: s }),
            // Unreachable: we inserted a File above.
            Node::Directory(_) => Err(FsError::NotAFile),
        }
    }

    /// Create a new subdirectory and return a handle to it. Errors with
    /// `AlreadyExists` if a node by that name already exists.
    pub fn create_dir(&mut self, name: String) -> Result<DirectoryHandle<'_>, FsError> {
        if self.0.contains_key(&name) {
            return Err(FsError::AlreadyExists);
        }
        self.0
            .insert(name.clone(), Node::Directory(BTreeMap::new()));
        match self.0.get_mut(&name).expect("just inserted") {
            Node::Directory(d) => Ok(DirectoryHandle(d)),
            // Unreachable: we inserted a Directory above.
            Node::File(_) => Err(FsError::NotADirectory),
        }
    }
}

/// A generalized handle: a found node is either a file or a directory, and the
/// caller decides which one they wanted via `file_handle` / `dir_handle`.
#[derive(Debug)]
pub enum NodeHandle<'a> {
    File(FileHandle<'a>),
    Directory(DirectoryHandle<'a>),
}

impl<'a> NodeHandle<'a> {
    pub fn file_handle(self) -> Result<FileHandle<'a>, FsError> {
        match self {
            NodeHandle::File(h) => Ok(h),
            NodeHandle::Directory(_) => Err(FsError::NotAFile),
        }
    }

    pub fn dir_handle(self) -> Result<DirectoryHandle<'a>, FsError> {
        match self {
            NodeHandle::Directory(h) => Ok(h),
            NodeHandle::File(_) => Err(FsError::NotADirectory),
        }
    }
}

/// A path to a single file or directory. A linked-list-shaped recursive type:
/// each `Directory` step names a directory component and points at the rest.
pub enum Path {
    File(String),
    Directory(String, Box<Path>),
}

impl Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Path::File(name) => write!(f, "{}", name),
            Path::Directory(name, rest) => write!(f, "{}/{}", name, rest),
        }
    }
}

impl FromIterator<String> for Path {
    fn from_iter<T>(iter: T) -> Path
    where
        T: IntoIterator<Item = String>,
    {
        // Build from right to left: the last element is a File leaf, every
        // earlier element wraps the running tail in a Directory.
        let mut tail: Option<Path> = None;
        for s in iter.into_iter().collect::<Vec<_>>().into_iter().rev() {
            tail = Some(match tail {
                None => Path::File(s),
                Some(t) => Path::Directory(s, Box::new(t)),
            });
        }
        tail.expect("Path::from_iter: empty iterator")
    }
}

/// Anything you can `find` a `Path` inside of. Both the whole `Filesystem`
/// (absolute lookup from root) and a `DirectoryHandle` (lookup relative to
/// the directory) implement this.
pub trait Find {
    fn find<'a>(&'a mut self, path: &Path) -> Result<NodeHandle<'a>, FsError>;
}

impl Find for Filesystem {
    fn find<'a>(&'a mut self, path: &Path) -> Result<NodeHandle<'a>, FsError> {
        find_in_dir(&mut self.root, path)
    }
}

impl<'b> Find for DirectoryHandle<'b> {
    fn find<'a>(&'a mut self, path: &Path) -> Result<NodeHandle<'a>, FsError> {
        // Reborrow self.0 with the shorter lifetime 'a, so the returned
        // NodeHandle<'a> borrows from `self`, not from the original 'b.
        find_in_dir(&mut *self.0, path)
    }
}

// Recursive helper that walks `path` starting at `dir`.
//
// At a leaf (`Path::File`), we look up the name and return whichever node we
// find (could be a File or a Directory). The caller picks the variant via
// `NodeHandle::file_handle` / `dir_handle`.
//
// At an interior step (`Path::Directory`), the named entry MUST be a
// directory, otherwise we cannot descend.
fn find_in_dir<'a>(
    dir: &'a mut BTreeMap<String, Node>,
    path: &Path,
) -> Result<NodeHandle<'a>, FsError> {
    match path {
        Path::File(name) => {
            let node = dir.get_mut(name).ok_or(FsError::NotFound)?;
            match node {
                Node::File(contents) => Ok(NodeHandle::File(FileHandle { contents })),
                Node::Directory(children) => {
                    Ok(NodeHandle::Directory(DirectoryHandle(children)))
                }
            }
        }
        Path::Directory(name, rest) => {
            let node = dir.get_mut(name).ok_or(FsError::NotFound)?;
            match node {
                Node::Directory(children) => find_in_dir(children, rest),
                Node::File(_) => Err(FsError::NotADirectory),
            }
        }
    }
}
