//! Review a merge before committing and resolve text conflicts from the index.
use super::{GitFailure, Repository, repository::safe_path};
use crate::features::project_files::{self, Document};
use crate::integrations::git::Run;
use std::path::Path;

const MAX_PREVIEW: usize = 2 * 1024 * 1024;

#[derive(Clone)]
pub struct Conflict {
    pub document: Document,
    pub current: Option<String>,
    pub incoming: Option<String>,
    index: Vec<u8>,
}

impl Repository {
    pub fn merge_branch(
        &self,
        source: &str,
        remote: bool,
        destination: &str,
    ) -> Result<String, GitFailure> {
        self.require_merge_trust()?;
        let status = self.status()?;
        if status.head != destination || status.detached || status.initial {
            return Err(GitFailure::other(
                "La rama de destino cambió o no tiene commits.",
            ));
        }
        if self.merge_in_progress() || !status.entries.is_empty() {
            return Err(GitFailure::other(
                "Termina la operación actual o aparta tus cambios antes de fusionar.",
            ));
        }
        let prefix = if remote { "refs/remotes" } else { "refs/heads" };
        let source = format!("{prefix}/{source}");
        self.ok(Run::new(["check-ref-format", &source]).read_only())?;
        let output = self.exec(Run::new([
            "merge",
            "--no-ff",
            "--no-commit",
            "--no-autostash",
            "--",
            &source,
        ]))?;
        if self.merge_in_progress() {
            return Ok(if self.status()?.conflicts().is_empty() {
                "Fusión preparada. Revisa los cambios y pulsa «Finalizar fusión»."
            } else {
                "Fusión en pausa. Abre los archivos en conflicto para resolverlos."
            }
            .into());
        }
        if output.ok() {
            Ok("La rama actual ya contiene esos cambios.".into())
        } else {
            Err(super::problem::failure(&output))
        }
    }

    pub fn finish_merge(&self) -> Result<String, GitFailure> {
        self.require_merge_trust()?;
        if !self.merge_in_progress() {
            return Err(GitFailure::other("No hay una fusión en curso."));
        }
        let status = self.status()?;
        if !status.conflicts().is_empty() {
            return Err(GitFailure::other(
                "Resuelve todos los archivos en conflicto antes de finalizar.",
            ));
        }
        if status.entries.iter().any(|entry| entry.unstaged()) {
            return Err(GitFailure::other(
                "Hay cambios sin preparar. Revísalos y prepáralos antes de finalizar la fusión.",
            ));
        }
        self.ok(Run::new(["commit", "--no-edit"]))?;
        Ok("Fusión guardada.".into())
    }

    pub fn read_conflict(&self, path: &str) -> Result<Conflict, GitFailure> {
        let index = self.conflict_index(path)?;
        let stage = |number| -> Result<Option<String>, GitFailure> {
            let Some(hash) = index.split(|b| *b == 0).find_map(|record| {
                let header = std::str::from_utf8(record.split(|b| *b == b'\t').next()?).ok()?;
                let mut fields = header.split_whitespace();
                let mode = fields.next()?;
                let hash = fields.next()?;
                (fields.next()? == number).then_some((mode, hash))
            }) else {
                return Ok(None);
            };
            if !matches!(hash.0, "100644" | "100755") {
                return Err(GitFailure::other(
                    "El editor de fusión solo admite archivos de texto normales.",
                ));
            }
            let blob = self.ok(Run::new(["cat-file", "blob", hash.1])
                .read_only()
                .max_output(MAX_PREVIEW))?;
            if blob.stdout.contains(&0) {
                return Err(GitFailure::other("El conflicto contiene datos binarios."));
            }
            String::from_utf8(blob.stdout)
                .map(Some)
                .map_err(|_| GitFailure::other("El conflicto no contiene texto UTF-8."))
        };
        let relative = Path::new(path);
        let full = project_files::resolve(&self.root, relative).map_err(GitFailure::other)?;
        if !full.is_file() {
            return Err(GitFailure::other(
                "El editor de fusión requiere un archivo de trabajo normal.",
            ));
        }
        let document = project_files::read(&self.root, relative).map_err(GitFailure::other)?;
        Ok(Conflict {
            document,
            current: stage("2")?,
            incoming: stage("3")?,
            index,
        })
    }

    pub fn resolve_conflict(
        &self,
        path: &str,
        snapshot: &Conflict,
        text: &str,
    ) -> Result<String, GitFailure> {
        self.require_merge_trust()?;
        if snapshot.document.relative != Path::new(path)
            || self.conflict_index(path)? != snapshot.index
        {
            return Err(GitFailure::other(
                "El conflicto cambió. Vuelve a abrirlo antes de preparar el resultado.",
            ));
        }
        if first_block(text).is_some()
            || text.lines().any(|line| {
                ["<<<<<<<", "|||||||", ">>>>>>>"]
                    .iter()
                    .any(|marker| line.starts_with(marker))
            })
        {
            return Err(GitFailure::other(
                "Aún quedan marcas de conflicto en el resultado.",
            ));
        }
        project_files::save(&self.root, &snapshot.document, text).map_err(GitFailure::other)?;
        self.stage(&[path.to_owned()]).map_err(|error| {
            GitFailure::other(format!(
                "El resultado quedó guardado en disco. Git no pudo prepararlo: {}",
                error.message
            ))
        })?;
        Ok(format!("Resolución preparada: {path}"))
    }

    fn conflict_index(&self, path: &str) -> Result<Vec<u8>, GitFailure> {
        safe_path(path)?;
        if self.project_path(path).is_none() {
            return Err(GitFailure::other(
                "El archivo está fuera del proyecto abierto.",
            ));
        }
        let output = self.ok(Run::new(["ls-files", "--unmerged", "-z", "--", path]).read_only())?;
        // A pathspec may match a directory. Require exact matches before reading any blobs.
        if output.stdout.is_empty()
            || output
                .stdout
                .split(|b| *b == 0)
                .filter(|record| !record.is_empty())
                .any(|record| record.splitn(2, |b| *b == b'\t').nth(1) != Some(path.as_bytes()))
        {
            return Err(GitFailure::other("Ese archivo ya no está en conflicto."));
        }
        Ok(output.stdout)
    }

    fn require_merge_trust(&self) -> Result<(), GitFailure> {
        if self.trusted {
            Ok(())
        } else {
            Err(GitFailure::other(
                "Concede confianza al proyecto antes de ejecutar la fusión.",
            ))
        }
    }
}

pub struct Block<'a> {
    before: &'a str,
    pub current: &'a str,
    pub incoming: &'a str,
    after: &'a str,
}

impl Block<'_> {
    pub fn resolve(&self, incoming: bool) -> String {
        let chosen = if incoming {
            self.incoming
        } else {
            self.current
        };
        [self.before, chosen, self.after].concat()
    }
}

/// Finds the first complete Git conflict block, including merge and diff3 styles.
pub fn first_block(text: &str) -> Option<Block<'_>> {
    let mut offset = 0;
    let mut start = None;
    let (mut width, mut current, mut separator, mut incoming_start) = (0, 0, None, 0);
    for line in text.split_inclusive('\n') {
        let end = offset + line.len();
        let marker = line.trim_end_matches(['\r', '\n']);
        if start.is_none() {
            width = marker.bytes().take_while(|byte| *byte == b'<').count();
            if width > 0 && marker.as_bytes().get(width) == Some(&b' ') {
                start = Some(offset);
                current = end;
            }
        } else if separator.is_none()
            && marker.len() == width
            && marker.bytes().all(|byte| byte == b'=')
        {
            separator = Some(offset);
            incoming_start = end;
        } else if let (Some(start), Some(separator)) = (start, separator)
            && marker.bytes().take_while(|byte| *byte == b'>').count() == width
            && marker.as_bytes().get(width) == Some(&b' ')
        {
            let current_end = text[current..separator]
                .split_inclusive('\n')
                .scan(current, |at, line| {
                    let here = *at;
                    *at += line.len();
                    Some((here, line))
                })
                .find(|(_, line)| {
                    line.bytes().take_while(|byte| *byte == b'|').count() == width
                        && line.as_bytes().get(width) == Some(&b' ')
                })
                .map_or(separator, |(index, _)| index);
            return Some(Block {
                before: &text[..start],
                current: &text[current..current_end],
                incoming: &text[incoming_start..offset],
                after: &text[end..],
            });
        }
        offset = end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::first_block;

    fn resolve_first_block(text: &str, incoming: bool) -> Option<String> {
        first_block(text).map(|block| block.resolve(incoming))
    }

    #[test]
    fn keeps_surrounding_changes_and_strips_diff3_base_when_choosing_a_block() {
        let conflict = "antes\r\n<<<<<<< HEAD\r\nlocal\r\n||||||| base\r\noriginal\r\n=======\r\nremoto\r\n>>>>>>> feature\r\ndespués";
        assert_eq!(
            resolve_first_block(conflict, false).as_deref(),
            Some("antes\r\nlocal\r\ndespués")
        );
        assert_eq!(
            resolve_first_block(conflict, true).as_deref(),
            Some("antes\r\nremoto\r\ndespués")
        );
        assert_eq!(resolve_first_block("simple\n", true), None);
    }
}
