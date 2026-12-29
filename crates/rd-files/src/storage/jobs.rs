//! Work too long to do at once, done a part at a time so that the screen can show how far it
//! is and it can be cancelled.

use crate::disk;
use crate::doc::Doc;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// The most an archive may unpack to.
const MOST_UNPACKED: u64 = 1 << 30;
const PART: usize = 64 << 10;

enum Step {
    Folder(PathBuf),
    Copy(PathBuf, PathBuf),
    Remove(PathBuf),
    Pack(PathBuf, String),
    PackFolder(String),
    Unpack(usize, PathBuf),
}

/// The file being worked on.
struct Copying {
    from: File,
    /// `None` when it goes into the archive being made.
    to: Option<(File, PathBuf)>,
}

pub struct Job {
    steps: VecDeque<Step>,
    copying: Option<Copying>,
    packing: Option<(ZipWriter<File>, PathBuf)>,
    unpacking: Option<ZipArchive<File>>,
    saving: Option<Saving>,
    pub done: u64,
    pub total: u64,
}

/// An edited text on its way to disk, beside the file it will replace.
struct Saving {
    doc: Rc<RefCell<Doc>>,
    file: File,
    unfinished: PathBuf,
    target: PathBuf,
}

fn broken(error: zip::result::ZipError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

impl Job {
    fn new() -> Self {
        Self {
            steps: VecDeque::new(),
            copying: None,
            packing: None,
            unpacking: None,
            saving: None,
            done: 0,
            total: 0,
        }
    }

    /// Copies each of `paths` into `folder`, writing over nothing; then removes the originals
    /// if they are being moved.
    pub fn copy(paths: &[PathBuf], folder: &Path, moving: bool) -> io::Result<Self> {
        let mut job = Self::new();
        for path in paths {
            if folder.starts_with(path) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "a folder cannot go inside itself",
                ));
            }
            let item = disk::Item::at(path.clone()).ok_or(io::ErrorKind::NotFound)?;
            let target = disk::free(folder, &item.name);
            // Within one place a move takes no time.
            if moving && fs::rename(path, &target).is_ok() {
                continue;
            }
            job.plan(&item, &target);
            if moving {
                job.steps.push_back(Step::Remove(path.clone()));
            }
        }
        Ok(job)
    }

    fn plan(&mut self, item: &disk::Item, target: &Path) {
        if item.folder {
            self.steps.push_back(Step::Folder(target.to_owned()));
            // Hidden ones too: a move removes the whole of the original.
            for child in disk::children(&item.path) {
                self.plan(&child, &target.join(&child.name));
            }
        } else if item.path.is_file() {
            self.total += item.size;
            self.steps
                .push_back(Step::Copy(item.path.clone(), target.to_owned()));
        }
    }

    /// Writes `doc` over the file at `target`. Being stopped part way leaves what was there.
    pub fn save(doc: Rc<RefCell<Doc>>, target: &Path) -> io::Result<Self> {
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        let unfinished = target.with_file_name(format!(".{name}"));
        let _ = fs::remove_file(&unfinished);
        let file = File::create_new(&unfinished)?;
        let mut job = Self::new();
        job.total = doc.borrow().len();
        job.saving = Some(Saving {
            doc,
            file,
            unfinished,
            target: target.to_owned(),
        });
        Ok(job)
    }

    pub fn delete(paths: &[PathBuf]) -> Self {
        let mut job = Self::new();
        job.total = paths.len() as u64;
        job.steps = paths.iter().cloned().map(Step::Remove).collect();
        job
    }

    /// Puts `paths` in a new archive at `archive`.
    pub fn pack(paths: &[PathBuf], archive: &Path) -> io::Result<Self> {
        let mut job = Self::new();
        for path in paths {
            let item = disk::Item::at(path.clone()).ok_or(io::ErrorKind::NotFound)?;
            job.plan_packed(&item, item.name.clone());
        }
        let file = File::create_new(archive)?;
        job.packing = Some((ZipWriter::new(file), archive.to_owned()));
        Ok(job)
    }

    fn plan_packed(&mut self, item: &disk::Item, name: String) {
        if item.folder {
            self.steps.push_back(Step::PackFolder(name.clone()));
            for child in disk::list(&item.path) {
                self.plan_packed(&child, format!("{name}/{}", child.name));
            }
        } else if item.path.is_file() {
            self.total += item.size;
            self.steps.push_back(Step::Pack(item.path.clone(), name));
        }
    }

    /// Unpacks `archive` into the new folder `folder`. What would land outside it, or hidden,
    /// is left out.
    pub fn unpack(archive: &Path, folder: &Path) -> io::Result<Self> {
        let mut job = Self::new();
        let mut zip = ZipArchive::new(File::open(archive)?).map_err(broken)?;
        job.steps.push_back(Step::Folder(folder.to_owned()));
        for at in 0..zip.len().min(5000) {
            let entry = zip.by_index_raw(at).map_err(broken)?;
            let Some(inside) = entry.enclosed_name() else {
                continue;
            };
            let hidden = inside
                .iter()
                .any(|part| part.to_string_lossy().starts_with('.'));
            if hidden || entry.is_symlink() {
                continue;
            }
            let target = folder.join(inside);
            if entry.is_dir() {
                job.steps.push_back(Step::Folder(target));
            } else {
                job.total = job.total.saturating_add(entry.size());
                job.steps.push_back(Step::Unpack(at, target));
            }
        }
        if job.total > MOST_UNPACKED {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "too large"));
        }
        job.unpacking = Some(zip);
        Ok(job)
    }

    /// Works for about `budget`. `true` once there is nothing left. After an error nothing is
    /// left part made.
    pub fn work(&mut self, budget: Duration) -> io::Result<bool> {
        let done = self.proceed(budget);
        if done.is_err() {
            self.cancel();
        }
        done
    }

    fn proceed(&mut self, budget: Duration) -> io::Result<bool> {
        let started = Instant::now();
        let mut part = vec![0; PART];
        while started.elapsed() < budget {
            if let Some(saving) = &mut self.saving {
                let bytes = saving.doc.borrow().read(self.done, self.done + PART as u64);
                if bytes.is_empty() {
                    saving.file.sync_all()?;
                    fs::rename(&saving.unfinished, &saving.target)?;
                    self.saving = None;
                    return Ok(true);
                }
                saving.file.write_all(&bytes)?;
                self.done += bytes.len() as u64;
                continue;
            }
            if let Some(copying) = &mut self.copying {
                let read = copying.from.read(&mut part)?;
                if read == 0 {
                    if let Some((to, _)) = &copying.to {
                        to.sync_all()?;
                    }
                    self.copying = None;
                } else if let Some((to, _)) = &mut copying.to {
                    to.write_all(&part[..read])?;
                    self.done += read as u64;
                } else if let Some((zip, _)) = &mut self.packing {
                    zip.write_all(&part[..read])?;
                    self.done += read as u64;
                }
                continue;
            }
            let Some(step) = self.steps.pop_front() else {
                if let Some((zip, _)) = self.packing.take() {
                    zip.finish().map_err(broken)?.sync_all()?;
                }
                return Ok(true);
            };
            self.start(step)?;
        }
        Ok(false)
    }

    fn start(&mut self, step: Step) -> io::Result<()> {
        match step {
            Step::Folder(path) => fs::create_dir_all(path)?,
            Step::Copy(from, to) => {
                let from = File::open(from)?;
                let file = File::create_new(&to)?;
                self.copying = Some(Copying {
                    from,
                    to: Some((file, to)),
                });
            }
            Step::Remove(path) => {
                if fs::symlink_metadata(&path)?.is_dir() {
                    fs::remove_dir_all(path)?;
                } else {
                    fs::remove_file(path)?;
                }
                // Only a delete counts in things removed.
                if self.unpacking.is_none() && self.done < self.total {
                    self.done += 1;
                }
            }
            Step::PackFolder(name) => {
                if let Some((zip, _)) = &mut self.packing {
                    zip.add_directory(name, SimpleFileOptions::default())
                        .map_err(broken)?;
                }
            }
            Step::Pack(from, name) => {
                if let Some((zip, _)) = &mut self.packing {
                    zip.start_file(name, SimpleFileOptions::default())
                        .map_err(broken)?;
                    self.copying = Some(Copying {
                        from: File::open(from)?,
                        to: None,
                    });
                }
            }
            Step::Unpack(at, to) => {
                let Some(zip) = &mut self.unpacking else {
                    return Ok(());
                };
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent)?;
                }
                let entry = zip.by_index(at).map_err(broken)?;
                let size = entry.size();
                let mut file = File::create_new(&to)?;
                // Never more than the archive said, whatever is inside.
                if let Err(error) = io::copy(&mut entry.take(size), &mut Blocks(&mut file)) {
                    let _ = fs::remove_file(&to);
                    return Err(error);
                }
                self.done += size;
            }
        }
        Ok(())
    }

    /// Stops, removing what is only part made.
    pub fn cancel(&mut self) {
        self.steps.clear();
        if let Some(saving) = self.saving.take() {
            let _ = fs::remove_file(saving.unfinished);
        }
        if let Some(Copying {
            to: Some((_, path)),
            ..
        }) = self.copying.take()
        {
            let _ = fs::remove_file(path);
        }
        if let Some((_, path)) = self.packing.take() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Writes by the ordinary call, as the sandbox does not allow the kernel's own copying.
struct Blocks<'a>(&'a mut File);

impl Write for Blocks<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::tests::roots;

    fn finish(mut job: Job) {
        while !job.work(Duration::from_secs(1)).unwrap() {}
    }

    #[test]
    fn a_job_that_fails_leaves_nothing_half_made() {
        let roots = roots("failed-jobs");
        let target = roots.shared.join("half");
        let mut job = Job::new();
        // Opens, and cannot be read from the start.
        job.steps
            .push_back(Step::Copy("/proc/self/mem".into(), target.clone()));
        assert!(job.work(Duration::from_secs(1)).is_err());
        assert!(!target.exists());
    }

    #[test]
    fn folders_are_copied_moved_packed_and_unpacked() {
        let roots = roots("jobs");
        let folder = roots.shared.join("a");
        fs::create_dir_all(folder.join("in")).unwrap();
        fs::write(folder.join("in/n.txt"), "text").unwrap();
        fs::write(folder.join(".kept"), "").unwrap();

        finish(Job::copy(std::slice::from_ref(&folder), &roots.shared, false).unwrap());
        assert_eq!(disk::total(&roots.shared.join("a 2")), (1, 4));
        assert!(Job::copy(std::slice::from_ref(&folder), &folder.join("in"), false).is_err());
        finish(Job::copy(std::slice::from_ref(&folder), &roots.card, true).unwrap());
        assert!(!folder.exists());
        assert!(
            roots.card.join("a/.kept").exists(),
            "a move keeps hidden files"
        );

        let archive = roots.card.join("a.zip");
        finish(Job::pack(&[roots.card.join("a")], &archive).unwrap());
        finish(Job::unpack(&archive, &roots.card.join("out")).unwrap());
        let unpacked = roots.card.join("out/a/in/n.txt");
        assert_eq!(fs::read_to_string(unpacked).unwrap(), "text");

        finish(Job::delete(std::slice::from_ref(&archive)));
        assert!(!archive.exists());
    }

    #[test]
    fn an_archive_cannot_write_outside_its_folder() {
        let roots = roots("slip");
        let archive = roots.shared.join("bad.zip");
        let mut zip = ZipWriter::new(File::create(&archive).unwrap());
        for name in ["../out.txt", ".hidden", "fine.txt"] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(b"x").unwrap();
        }
        zip.finish().unwrap();
        let folder = roots.shared.join("to");
        finish(Job::unpack(&archive, &folder).unwrap());
        assert!(!roots.shared.join("out.txt").exists());
        assert_eq!(disk::list(&folder).len(), 1);
    }
}
