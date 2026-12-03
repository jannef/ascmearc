//! Little-endian fields in and out of bytes, read with `from_le_bytes` and never past the end
//! of the slice: the packed piece and the timed score are read by the same few functions.

use crate::Error;
use alloc::vec::Vec;

/// Bytes being written.
#[derive(Debug, Default)]
pub(crate) struct Out(pub(crate) Vec<u8>);

impl Out {
    pub(crate) fn with_capacity(capacity: usize) -> Out {
        Out(Vec::with_capacity(capacity))
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u128(&mut self, value: u128) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn i32(&mut self, value: i32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn i64(&mut self, value: i64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn f64(&mut self, value: f64) {
        self.0.extend_from_slice(&value.to_bits().to_le_bytes());
    }

    /// A count, as a `u32`.
    pub(crate) fn len(&mut self, value: usize) {
        self.u32(u32::try_from(value).expect("a table of at most u32::MAX records"));
    }
}

/// Bytes being read, from `at` on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct In<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) at: usize,
}

impl<'a> In<'a> {
    /// A reader of `bytes` from byte `at`.
    pub(crate) fn at(bytes: &'a [u8], at: usize) -> In<'a> {
        In { bytes, at }
    }

    pub(crate) fn take<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let end = self
            .at
            .checked_add(N)
            .filter(|&end| end <= self.bytes.len());
        let Some(end) = end else {
            return Err(Error::damaged(format!(
                "the bytes end early: {} wanted at {}, {} there",
                N,
                self.at,
                self.bytes.len()
            )));
        };
        let mut out = [0; N];
        out.copy_from_slice(&self.bytes[self.at..end]);
        self.at = end;
        Ok(out)
    }

    /// `n` bytes as a slice.
    pub(crate) fn slice(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&end| end <= self.bytes.len());
        let Some(end) = end else {
            return Err(Error::damaged(format!(
                "the bytes end early: {n} wanted at {}",
                self.at
            )));
        };
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.take()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.take()?))
    }

    pub(crate) fn i32(&mut self) -> Result<i32, Error> {
        Ok(i32::from_le_bytes(self.take()?))
    }

    pub(crate) fn i64(&mut self) -> Result<i64, Error> {
        Ok(i64::from_le_bytes(self.take()?))
    }

    pub(crate) fn f64(&mut self) -> Result<f64, Error> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }

    /// A count of records of `size` bytes each, refused when the bytes left cannot hold them:
    /// a damaged count asks for no memory.
    pub(crate) fn count(&mut self, size: usize) -> Result<usize, Error> {
        let n = self.u32()? as usize;
        let left = self.bytes.len() - self.at;
        if n.checked_mul(size).is_none_or(|need| need > left) {
            return Err(Error::damaged(format!(
                "a table of {n} records of {size} bytes, with {left} bytes left"
            )));
        }
        Ok(n)
    }

    pub(crate) fn done(&self) -> Result<(), Error> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(Error::damaged(format!(
                "the bytes run on: {} after their end",
                self.bytes.len() - self.at
            )))
        }
    }
}

/// Fixed-size reads at a known offset, for the timed score's records: `None` outside the slice.
pub(crate) fn field<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    let slice = bytes.get(at..at.checked_add(N)?)?;
    let mut out = [0; N];
    out.copy_from_slice(slice);
    Some(out)
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> u16 {
    field(bytes, at).map_or(0, u16::from_le_bytes)
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    field(bytes, at).map_or(0, u32::from_le_bytes)
}

pub(crate) fn u64_at(bytes: &[u8], at: usize) -> u64 {
    field(bytes, at).map_or(0, u64::from_le_bytes)
}

pub(crate) fn u128_at(bytes: &[u8], at: usize) -> u128 {
    field(bytes, at).map_or(0, u128::from_le_bytes)
}

pub(crate) fn i64_at(bytes: &[u8], at: usize) -> i64 {
    field(bytes, at).map_or(0, i64::from_le_bytes)
}

pub(crate) fn f64_at(bytes: &[u8], at: usize) -> f64 {
    field(bytes, at).map_or(0.0, |b| f64::from_bits(u64::from_le_bytes(b)))
}
