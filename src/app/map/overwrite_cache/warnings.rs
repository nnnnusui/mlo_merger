//! The overwrites that do not take effect (`warnings.json`).

use super::Result;
use crate::app::map::overwrite::{
  IgnoredOverwrite, IgnoredOverwriteReason, OverwriteFingerprint, Overwrites,
};
use crate::app::map::source_cache::MergeInputs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What does not take effect of the overwrites, against the current source and vanilla caches.
/// It is current state, not a change: each entry is listed until the overwrites or the files
/// change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(specta::Type))]
pub struct OverwriteWarnings {
  /// Resource and vanilla overwrites not applied because the files they name are missing or
  /// differ from those they were written against, as after a source or vanilla update.
  pub ignored_overwrites: Vec<IgnoredOverwrite>,
}

impl OverwriteWarnings {
  /// Whether there is nothing to warn about.
  pub fn is_empty(&self) -> bool {
    self.ignored_overwrites.is_empty()
  }

  /// Logs each entry as a warning.
  pub fn log(&self) {
    for overwrite in &self.ignored_overwrites {
      let file = match &overwrite.resource {
        Some(resource) => format!("{} ({resource})", overwrite.file),
        None => format!("vanilla {}", overwrite.file),
      };
      let reason = match overwrite.reason {
        IgnoredOverwriteReason::UnsupportedFormat => "is of a format overwrites do not support yet",
        IgnoredOverwriteReason::MissingSource => "names no merged source stream file",
        IgnoredOverwriteReason::SourceChanged => "was written against another source file",
        IgnoredOverwriteReason::MissingVanilla => "names no latest vanilla file",
        IgnoredOverwriteReason::VanillaChanged => "was written against another vanilla file",
      };
      tracing::warn!("Overwrite of {file} {reason}; not applied");
    }
  }
}

/// The warnings for `overwrites` against `inputs`, as the source cache lists them, and the
/// latest vanilla files in `vanilla_cache_dir`.
///
/// A resource overwrite is compared with its source YMAP and the baseline its diff is taken
/// against: the latest vanilla file of that name, or the empty YMAP for an added YMAP. A vanilla
/// overwrite applies to the latest vanilla file only when that file is the version it names, or
/// the title update's patch of that version, and is then compared with it.
pub fn collect(
  inputs: &MergeInputs,
  overwrites: &Overwrites,
  vanilla_cache_dir: &Path,
) -> Result<OverwriteWarnings> {
  let mut warnings = OverwriteWarnings::default();
  let latest = crate::app::map::vanilla_cache::latest_files(vanilla_cache_dir)?
    .into_iter()
    .map(|file| (file.name.to_ascii_lowercase(), file))
    .collect::<BTreeMap<_, _>>();
  let mut sources = inputs.ymap_by_key();
  sources.extend(inputs.ybn.iter().map(|source| (source.stream_key(), source)));
  for (resource, stream_path) in overwrites.keys() {
    let Some(overwrite) = overwrites.stream_file(resource, stream_path) else {
      continue;
    };
    let file_key = (resource.to_string(), stream_path.to_string());
    if !crate::app::map::overwrite::supports(stream_path) {
      warnings.ignored_overwrites.push(IgnoredOverwrite {
        resource: Some(resource.to_string()),
        file: stream_path.to_string(),
        reason: IgnoredOverwriteReason::UnsupportedFormat,
      });
      continue;
    }
    // One leaving out a stream file applies while a resource ships it.
    if overwrite.ignore && sources.contains_key(&file_key) {
      continue;
    }
    let source = sources.get(&file_key);
    let vanilla = match source {
      Some(source)
        if inputs.added_stream_files.contains(&source.file_name.to_ascii_lowercase()) =>
      {
        Some(OverwriteFingerprint::empty_baseline()?)
      }
      Some(source) => latest
        .get(&source.file_name.to_ascii_lowercase())
        .map(|file| OverwriteFingerprint::read(&file.path))
        .transpose()?,
      None => None,
    };
    let reason = match (source, vanilla) {
      (Some(source), Some(vanilla)) => {
        overwrite.ignored_because(&OverwriteFingerprint::read(&source.path)?, &vanilla)
      }
      _ => Some(IgnoredOverwriteReason::MissingSource),
    };
    if let Some(reason) = reason {
      warnings.ignored_overwrites.push(IgnoredOverwrite {
        resource: Some(resource.to_string()),
        file: stream_path.to_string(),
        reason,
      });
    }
  }
  for (object, overwrite) in overwrites.vanilla_files() {
    let name = object.rsplit('/').next().unwrap_or(object);
    let reason = match latest.get(name) {
      // A newer version of the file replaced the one the overwrite names.
      Some(vanilla)
        if crate::app::map::overwrite::vanilla_document_key(&vanilla.object) != *object =>
      {
        Some(IgnoredOverwriteReason::VanillaChanged)
      }
      Some(vanilla) => (overwrite.base != OverwriteFingerprint::read(&vanilla.path)?)
        .then_some(IgnoredOverwriteReason::VanillaChanged),
      None => Some(IgnoredOverwriteReason::MissingVanilla),
    };
    if let Some(reason) = reason {
      warnings.ignored_overwrites.push(IgnoredOverwrite {
        resource: None,
        file: object.clone(),
        reason,
      });
    }
  }
  Ok(warnings)
}
