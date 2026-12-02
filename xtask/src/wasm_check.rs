//! A structural check of the optimized web build: the table wasm-bindgen's JS glue grows at
//! startup (`__wbindgen_externrefs`) must be a growable `externref` table. An older binaryen
//! (Ubuntu's apt package) exported the fixed-size function table under that name instead, and the
//! page failed with "WebAssembly.Table.grow(): failed to grow table by 4".

use std::path::Path;

/// The export the JS glue calls `grow` on.
const EXTERNREFS: &str = "__wbindgen_externrefs";
const EXTERNREF: u8 = 0x6f;

/// A table's element type and size limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Table {
    elem: u8,
    min: u64,
    max: Option<u64>,
}

pub fn check(wasm: &Path) -> Result<(), String> {
    let bytes = std::fs::read(wasm).map_err(|e| format!("cannot read {}: {e}", wasm.display()))?;
    match externrefs_table(&bytes)? {
        None => {
            eprintln!("note: {EXTERNREFS} is not exported; skipping the table check");
            Ok(())
        }
        Some(t) if t.elem == EXTERNREF && t.max.is_none_or(|max| max > t.min) => Ok(()),
        Some(t) => Err(format!(
            "{EXTERNREFS} is exported as a table the JS glue cannot grow ({t:?}); \
             wasm-opt is probably too old (use binaryen 133 or newer)"
        )),
    }
}

/// The web's audio module imports its memory and nothing else (docs/design/audio.md §6.6), as
/// `env.memory` with a first size of `pages` and no maximum: its scripts make each instance's
/// memory with that size (the worklet's fixed, the worker's growing), and a worklet's scope
/// may lack anything else.
pub fn only_memory(b: &[u8], pages: u64) -> Result<(), String> {
    let imports = imports(b)?;
    match imports.as_slice() {
        [(module, name, 2, Some((min, None)))]
            if module == "env" && name == "memory" && *min == pages =>
        {
            Ok(())
        }
        _ => Err(format!(
            "the audio module must import only `env.memory` of {pages} pages and no maximum; \
             it imports {imports:?}"
        )),
    }
}

/// An import: its module, its name, its kind, and a memory's limits.
type Import = (String, String, u8, Option<(u64, Option<u64>)>);

/// Every import of a module.
fn imports(b: &[u8]) -> Result<Vec<Import>, String> {
    if b.get(..8) != Some(b"\0asm\x01\0\0\0".as_slice()) {
        return Err("not a wasm module".into());
    }
    let mut found = Vec::new();
    let mut r = Reader { b, i: 8 };
    while r.i < b.len() {
        let id = r.byte()?;
        let size = r.leb()? as usize;
        let end = r.i + size;
        if id == 2 {
            for _ in 0..r.leb()? {
                let module = String::from_utf8_lossy(r.name()?).into_owned();
                let name = String::from_utf8_lossy(r.name()?).into_owned();
                let kind = r.byte()?;
                let limits = match kind {
                    0 => {
                        r.leb()?;
                        None
                    }
                    1 => {
                        r.table()?;
                        None
                    }
                    2 => Some(r.limits()?),
                    3 => {
                        r.byte()?;
                        r.byte()?;
                        None
                    }
                    other => return Err(format!("an import of kind {other}")),
                };
                found.push((module, name, kind, limits));
            }
        }
        r.i = end;
    }
    Ok(found)
}

/// The table exported as [`EXTERNREFS`], if any.
fn externrefs_table(b: &[u8]) -> Result<Option<Table>, String> {
    if b.get(..8) != Some(b"\0asm\x01\0\0\0".as_slice()) {
        return Err("not a wasm module".into());
    }
    let mut tables = Vec::new();
    let mut export = None;
    let mut r = Reader { b, i: 8 };
    while r.i < b.len() {
        let id = r.byte()?;
        let size = r.leb()? as usize;
        let end = r.i + size;
        match id {
            2 => {
                for _ in 0..r.leb()? {
                    r.name()?;
                    r.name()?;
                    match r.byte()? {
                        0 => {
                            r.leb()?;
                        }
                        1 => tables.push(r.table()?),
                        2 => {
                            r.limits()?;
                        }
                        3 => {
                            r.byte()?;
                            r.byte()?;
                        }
                        // Tags and newer import kinds: tables precede nothing we need here.
                        _ => break,
                    }
                }
            }
            4 => {
                for _ in 0..r.leb()? {
                    tables.push(r.table()?);
                }
            }
            7 => {
                for _ in 0..r.leb()? {
                    let name = r.name()?;
                    let kind = r.byte()?;
                    let index = r.leb()? as usize;
                    if kind == 1 && name == EXTERNREFS.as_bytes() {
                        export = Some(index);
                    }
                }
            }
            _ => {}
        }
        r.i = end;
    }
    match export {
        None => Ok(None),
        Some(i) => tables
            .get(i)
            .copied()
            .map(Some)
            .ok_or_else(|| format!("{EXTERNREFS} exports table {i}, which does not exist")),
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, String> {
        let x = *self.b.get(self.i).ok_or("truncated wasm")?;
        self.i += 1;
        Ok(x)
    }

    fn leb(&mut self) -> Result<u64, String> {
        let (mut result, mut shift) = (0u64, 0);
        loop {
            let x = self.byte()?;
            result |= u64::from(x & 0x7f) << shift;
            if x < 0x80 {
                return Ok(result);
            }
            shift += 7;
            if shift > 63 {
                return Err("bad LEB128 in wasm".into());
            }
        }
    }

    fn name(&mut self) -> Result<&'a [u8], String> {
        let len = self.leb()? as usize;
        let start = self.i;
        self.i += len;
        self.b
            .get(start..self.i)
            .ok_or_else(|| "truncated wasm".into())
    }

    fn limits(&mut self) -> Result<(u64, Option<u64>), String> {
        let flags = self.byte()?;
        let min = self.leb()?;
        let max = if flags & 1 == 1 {
            Some(self.leb()?)
        } else {
            None
        };
        Ok((min, max))
    }

    fn table(&mut self) -> Result<Table, String> {
        let elem = self.byte()?;
        let (min, max) = self.limits()?;
        Ok(Table { elem, min, max })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module with a fixed funcref table (0) and a growable externref table (1), exporting
    /// `export` as the externrefs table.
    fn module(export: u8) -> Vec<u8> {
        let mut b = b"\0asm\x01\0\0\0".to_vec();
        // Table section: funcref 3..=3, externref min 2, no max.
        b.extend([4, 8, 2, 0x70, 1, 3, 3, EXTERNREF, 0, 2]);
        let name = EXTERNREFS.as_bytes();
        let mut export_section = vec![1, name.len() as u8];
        export_section.extend(name);
        export_section.extend([1, export]);
        b.push(7);
        b.push(export_section.len() as u8);
        b.extend(export_section);
        b
    }

    /// A module whose import section is `imports`' bytes, behind their count.
    fn importing(count: u8, imports: &[u8]) -> Vec<u8> {
        let mut b = b"\0asm\x01\0\0\0".to_vec();
        b.extend([2, imports.len() as u8 + 1, count]);
        b.extend(imports);
        b
    }

    #[test]
    fn the_audio_module_imports_its_memory_alone() {
        // env.memory, min 32, no max.
        let memory = [
            3, b'e', b'n', b'v', 6, b'm', b'e', b'm', b'o', b'r', b'y', 2, 0, 32,
        ];
        assert_eq!(only_memory(&importing(1, &memory), 32), Ok(()));
        assert!(
            only_memory(&importing(1, &memory), 33).is_err(),
            "another size"
        );
        let mut fixed = memory.to_vec();
        fixed[12] = 1;
        fixed.push(40);
        assert!(only_memory(&importing(1, &fixed), 32).is_err(), "a maximum");
        // A function besides it.
        let mut two = memory.to_vec();
        two.extend([3, b'e', b'n', b'v', 1, b'f', 0, 0]);
        assert!(only_memory(&importing(2, &two), 32).is_err());
        // No import at all: its memory is its own.
        assert!(only_memory(&importing(0, &[]), 32).is_err());
    }

    #[test]
    fn accepts_the_externref_table_and_rejects_the_function_table() {
        let good = externrefs_table(&module(1)).expect("parses");
        assert_eq!(
            good,
            Some(Table {
                elem: EXTERNREF,
                min: 2,
                max: None
            })
        );
        let bad = externrefs_table(&module(0))
            .expect("parses")
            .expect("exported");
        assert_eq!(bad.elem, 0x70);
        assert_eq!(bad.max, Some(3));
    }
}
