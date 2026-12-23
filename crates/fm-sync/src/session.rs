//! Shared start-up for commands that read the running game: attach, find the game module, read
//! its file version, load the layouts. Read-only.

use std::path::Path;

use anyhow::{Context, Result};
use fm_layout::{LayoutSet, Selection};
use fm_memory::{Module, ProcessMemory, Region};

#[cfg(windows)]
pub fn attach(process: &str, module: &str) -> Result<(Box<dyn ProcessMemory>, u32)> {
    let proc = fm_memory::WinProcess::attach(process, module)?;
    let pid = proc.pid();
    Ok((Box::new(proc), pid))
}

#[cfg(not(windows))]
pub fn attach(_process: &str, _module: &str) -> Result<(Box<dyn ProcessMemory>, u32)> {
    anyhow::bail!("only Windows is supported for now (Mac is milestone 3)")
}

#[cfg(windows)]
pub fn module_file_version(path: &Path) -> Result<String> {
    Ok(fm_memory::file_version(path)?)
}

#[cfg(not(windows))]
pub fn module_file_version(_path: &Path) -> Result<String> {
    anyhow::bail!("file versions are only read on Windows for now")
}

/// The game is running but the module that holds the save is not loaded (no save is open yet).
#[derive(Debug)]
pub struct ModuleNotLoaded {
    pub process: String,
    pub module: String,
    pub loaded: usize,
}

impl std::fmt::Display for ModuleNotLoaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} is not loaded in {} (is a save loaded? {} modules are present)",
            self.module, self.process, self.loaded
        )
    }
}

impl std::error::Error for ModuleNotLoaded {}

pub fn find_module(mem: &dyn ProcessMemory, process: &str, name: &str) -> Result<Module> {
    let modules = mem.modules().context("listing modules")?;
    modules
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(name))
        .cloned()
        .ok_or_else(|| {
            anyhow::Error::new(ModuleNotLoaded { process: process.to_string(), module: name.to_string(), loaded: modules.len() })
        })
}

pub struct Session {
    pub mem: Box<dyn ProcessMemory>,
    pub pid: u32,
    pub module: Module,
    pub version: String,
    pub layouts: LayoutSet,
}

impl Session {
    /// Loads layouts (from `layouts_dir`, else the ones built into the binary; before touching the
    /// game, so a broken directory fails early), attaches with read and query rights only, and
    /// finds the module and its file version.
    pub fn open(process: &str, module: &str, layouts_dir: Option<&Path>) -> Result<Session> {
        let layouts = LayoutSet::load(layouts_dir).with_context(|| match layouts_dir {
            Some(d) => format!("loading layouts from {}", d.display()),
            None => "loading the built-in layouts".to_string(),
        })?;
        let (mem, pid) = attach(process, module)?;
        let module = find_module(mem.as_ref(), process, module)?;
        let version = module_file_version(&module.path)
            .with_context(|| format!("reading the file version of {}", module.path.display()))?;
        Ok(Session { mem, pid, module, version, layouts })
    }

    pub fn selection(&self) -> Result<Selection<'_>> {
        Ok(self.layouts.select(&self.version)?)
    }

    /// Committed, private, read-write regions: where the game database lives.
    pub fn data_regions(&self) -> Result<Vec<Region>> {
        Ok(self
            .mem
            .regions()
            .context("listing memory regions")?
            .into_iter()
            .filter(Region::is_game_data)
            .collect())
    }
}
