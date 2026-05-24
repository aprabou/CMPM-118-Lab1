# How did you approach the assignment?

I read the lab spec end-to-end first and then re-read `src/mem/tests.rs` to pin
down the exact public API the tests expect (field names, constructors, tuple
struct shape of `DirectoryHandle`, the `FsError` variants, etc.). The spec
gives you flexibility in your type design, but the tests are the ground truth,
so I let them drive the shape of my types.

I implemented the steps in the order the spec presents them, but I wrote all
the types up front (`Filesystem`, `Node`, `FileHandle`, `DirectoryHandle`,
`NodeHandle`, `Path`, `FsError`) and then filled in methods incrementally so
the compiler would give me feedback at each stage.

Step-by-step:

1. **Modeling.** I made `Node` an `enum` with `File(String)` and
   `Directory(BTreeMap<String, Node>)`. Using `BTreeMap` gets alphabetical
   ordering of children for free, which makes the tree-printing test pass
   without any extra sorting code.
2. **`Display for Filesystem`.** I split this into a public `fmt` that prints
   the leading `/` line, plus a private recursive helper `fmt_dir(dir, f,
   level)` that prints children with `3 * (level - 1)` spaces of indent. This
   matches the spec's recommendation of moving recursion into a helper.
3. **Handles.** `FileHandle<'a>` holds a `&'a mut String` directly, so writes
   propagate. `DirectoryHandle<'a>` is `pub struct DirectoryHandle<'a>(pub
   &'a mut BTreeMap<String, Node>)` because the tests construct it that way:
   `DirectoryHandle(&mut fs.root)`.
4. **`Path` and recursion.** I implemented `Display for Path` recursively and
   `FromIterator<String> for Path` by collecting into a `Vec`, reversing, and
   building the linked-list tail-first (the last element becomes
   `Path::File`, each earlier element wraps the running tail in
   `Path::Directory`).
5. **`find`.** I wrote a single recursive helper
   `find_in_dir(dir: &'a mut BTreeMap<...>, path: &Path) -> Result<NodeHandle<'a>, _>`,
   then implemented the `Find` trait for both `Filesystem` (passes
   `&mut self.root`) and `DirectoryHandle` (passes `&mut *self.0` so the
   reborrow gives the NodeHandle a lifetime tied to `&mut self`, not to the
   underlying `'a`). The intermediate `Path::Directory` step requires the
   named entry to be a directory (otherwise `NotADirectory`); a leaf
   `Path::File` lookup returns whatever node it finds and lets the caller
   pick the variant via `NodeHandle::file_handle` / `dir_handle`.
6. **`create` / `create_dir`.** Check `contains_key` first to return
   `AlreadyExists`, then `insert` and re-`get_mut` to obtain the borrow with
   the right lifetime. Trying to return a handle to the freshly inserted
   value without going back through `get_mut` runs afoul of the borrow
   checker because `insert` only returns the *old* value.
7. **`Find` trait + relative lookup.** Made `find` a trait method so the
   same name works on both `Filesystem` and `DirectoryHandle`, which is what
   the test `directory_handle_find_is_relative` exercises.

After the first compile, the only failures were missing `Debug` derives on
`Node`, `FileHandle`, `DirectoryHandle`, and `NodeHandle`. The tests use
`Result::expect_err`, which requires the `Ok` type to be `Debug`, so I added
`#[derive(Debug)]` to those types.

# Who, if at all, did you work with?

I worked on this alone, but I sanity-checked my tree-print output against
the expected string in `display_filesystem_tree_ordered` and against the
example output in the lab README.

# What online resources helped when working on this lab?

- The official Rust Book, especially the chapters on enums and pattern
  matching (Ch. 6), generic types/traits/lifetimes (Ch. 10), and the section
  on recursive types using `Box<T>` (Ch. 15.1 "Using Box<T> to Point to Data
  on the Heap" / Ch. 15.4 cons list example).
- The standard library docs for
  `std::collections::BTreeMap` (`get_mut`, `contains_key`, ordered
  iteration),
  `std::fmt::{Display, Formatter, Result}` and the `writeln!` macro,
  and the `FromIterator` trait.
- The Rust reference / nomicon discussion of reborrowing `&mut` references
  (`&mut *x`) to shorten a lifetime, which was the key trick for
  implementing `Find` on `DirectoryHandle` without leaking the outer
  lifetime `'a` into the returned `NodeHandle`.
