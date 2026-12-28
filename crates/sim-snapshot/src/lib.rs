//! Canonical primitives for race snapshots. State ownership and schema validation
//! stay in the simulation crates.

#![forbid(unsafe_code)]

use std::fmt;

mod fingerprint;
mod frozen;
pub use frozen::{FrozenBinding, FrozenMarkerCodec, FrozenValue};
mod labels;
mod state;
pub use fingerprint::sha256;
pub use state::{
    finish_record, read_field, read_owner_field, write_field, write_owner_field, OptionalOwner,
    OwnerCodec, OwnerSequence, State, ValueCodec,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Truncated,
    InvalidText,
    InvalidVariant(u16),
    UnexpectedField { expected: u16, actual: u16 },
    TrailingBytes,
    LengthOutOfRange,
    NonCanonicalField { previous: u16, actual: u16 },
    InvalidBool(u8),
    InvalidKind(u8),
    UnexpectedKind { expected: Kind, actual: Kind },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidText => f.write_str("invalid snapshot text"),
            Self::InvalidVariant(tag) => write!(f, "invalid variant {tag}"),
            Self::UnexpectedField { expected, actual } => {
                write!(f, "expected field {expected}, got {actual}")
            }
            Self::Truncated => f.write_str("truncated snapshot value"),
            Self::TrailingBytes => f.write_str("trailing bytes in snapshot value"),
            Self::LengthOutOfRange => f.write_str("snapshot length is out of range"),
            Self::NonCanonicalField { previous, actual } => {
                write!(
                    f,
                    "field ID {actual} must follow {previous} in increasing order"
                )
            }
            Self::InvalidBool(value) => write!(f, "invalid boolean tag {value}"),
            Self::InvalidKind(value) => write!(f, "unknown field kind {value}"),
            Self::UnexpectedKind { expected, actual } => {
                write!(f, "expected {expected:?} field, got {actual:?}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// Stable wire kind of a length-delimited field. Owners validate the schema
/// of records and the element type of sequences.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Kind {
    Bool = 1,
    Unsigned = 2,
    Signed = 3,
    Float64 = 4,
    Bytes = 5,
    Record = 6,
    Sequence = 7,
    Variant = 8,
}

impl TryFrom<u8> for Kind {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Bool),
            2 => Ok(Self::Unsigned),
            3 => Ok(Self::Signed),
            4 => Ok(Self::Float64),
            5 => Ok(Self::Bytes),
            6 => Ok(Self::Record),
            7 => Ok(Self::Sequence),
            8 => Ok(Self::Variant),
            other => Err(Error::InvalidKind(other)),
        }
    }
}

pub struct Encoder<'a> {
    bytes: &'a mut Vec<u8>,
}

impl Encoder<'_> {
    pub fn new(bytes: &mut Vec<u8>) -> Encoder<'_> {
        Encoder { bytes }
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub fn flag(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    pub fn f64(&mut self, value: f64) {
        self.u64(value.to_bits());
    }

    pub fn count(&mut self, count: usize) -> Result<(), Error> {
        self.u64(u64::try_from(count).map_err(|_| Error::LengthOutOfRange)?);
        Ok(())
    }

    /// Write a u32-length-prefixed value without allocating a temporary buffer.
    pub fn sized(
        &mut self,
        write: impl FnOnce(&mut Encoder<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let start = self.bytes.len();
        self.u32(0);
        let payload = self.bytes.len();
        let result = write(&mut Encoder::new(self.bytes)).and_then(|()| {
            u32::try_from(self.bytes.len() - payload).map_err(|_| Error::LengthOutOfRange)
        });
        match result {
            Ok(length) => {
                self.bytes[start..payload].copy_from_slice(&length.to_le_bytes());
                Ok(())
            }
            Err(error) => {
                self.bytes.truncate(start);
                Err(error)
            }
        }
    }
    pub fn record(&mut self) -> RecordEncoder<'_> {
        RecordEncoder {
            output: self.bytes,
            previous: 0,
        }
    }
}

/// Borrowed, bounded input. Reading a length does not allocate memory.
pub struct Decoder<'a> {
    bytes: &'a [u8],
}

impl<'a> Decoder<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub fn bytes(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let (value, rest) = self
            .bytes
            .split_at_checked(length)
            .ok_or(Error::Truncated)?;
        self.bytes = rest;
        Ok(value)
    }

    pub fn flag(&mut self) -> Result<bool, Error> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(Error::InvalidBool(other)),
        }
    }

    pub fn f64(&mut self) -> Result<f64, Error> {
        self.u64().map(f64::from_bits)
    }

    /// Read a count with an upper bound chosen by the owning schema.
    pub fn count(&mut self, maximum: usize) -> Result<usize, Error> {
        let count = usize::try_from(self.u64()?).map_err(|_| Error::LengthOutOfRange)?;
        if count > maximum {
            return Err(Error::LengthOutOfRange);
        }
        Ok(count)
    }

    pub fn record(&mut self) -> RecordDecoder<'_, 'a> {
        RecordDecoder {
            input: self,
            previous: 0,
        }
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len()
    }

    pub fn finish(self) -> Result<(), Error> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(Error::TrailingBytes)
        }
    }
}

macro_rules! integer {
    ($($name:ident),+ $(,)?) => {
        impl Encoder<'_> {
            $(
                pub fn $name(&mut self, value: $name) {
                    self.bytes(&value.to_le_bytes());
                }
            )+
        }

        impl Decoder<'_> {
            $(
                pub fn $name(&mut self) -> Result<$name, Error> {
                    let bytes = self.bytes(size_of::<$name>())?;
                    let array = bytes.try_into().map_err(|_| Error::Truncated)?;
                    Ok($name::from_le_bytes(array))
                }
            )+
        }
    };
}

integer!(u8, u16, u32, u64, i8, i32, i64, f32);

pub struct RecordEncoder<'a> {
    output: &'a mut Vec<u8>,
    previous: u16,
}

impl RecordEncoder<'_> {
    /// Append one field. The length is backpatched, avoiding an allocation per field.
    /// On error this field is discarded and the previous fields remain committed.
    pub fn field(
        &mut self,
        id: u16,
        kind: Kind,
        encode: impl FnOnce(&mut Encoder<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        check_id(self.previous, id)?;
        let start = self.output.len();
        self.output.extend_from_slice(&id.to_le_bytes());
        self.output.push(kind as u8);
        let length_offset = self.output.len();
        self.output.extend_from_slice(&0u32.to_le_bytes());
        let payload = self.output.len();
        let result = encode(&mut Encoder::new(self.output)).and_then(|()| {
            u32::try_from(self.output.len() - payload).map_err(|_| Error::LengthOutOfRange)
        });
        match result {
            Ok(length) => {
                self.output[length_offset..payload].copy_from_slice(&length.to_le_bytes());
                self.previous = id;
                Ok(())
            }
            Err(error) => {
                self.output.truncate(start);
                Err(error)
            }
        }
    }
}

pub struct RecordDecoder<'input, 'a> {
    input: &'input mut Decoder<'a>,
    previous: u16,
}

impl<'a> RecordDecoder<'_, 'a> {
    /// Read the next complete field without allocation. The schema decides
    /// whether to reject unknown fields and whether all required fields appeared.
    pub fn next_field(&mut self) -> Result<Option<Field<'a>>, Error> {
        if self.input.bytes.is_empty() {
            return Ok(None);
        }
        let id = self.input.u16()?;
        check_id(self.previous, id)?;
        let kind = Kind::try_from(self.input.u8()?)?;
        let length = usize::try_from(self.input.u32()?).map_err(|_| Error::LengthOutOfRange)?;
        let bytes = self.input.bytes(length)?;
        self.previous = id;
        Ok(Some(Field { id, kind, bytes }))
    }
}

pub struct Field<'a> {
    pub id: u16,
    pub kind: Kind,
    bytes: &'a [u8],
}

impl<'a> Field<'a> {
    pub fn decode<T>(
        self,
        expected: Kind,
        decode: impl FnOnce(&mut Decoder<'a>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if self.kind != expected {
            return Err(Error::UnexpectedKind {
                expected,
                actual: self.kind,
            });
        }
        let mut input = Decoder::new(self.bytes);
        let value = decode(&mut input)?;
        input.finish()?;
        Ok(value)
    }
}

fn check_id(previous: u16, actual: u16) -> Result<(), Error> {
    if actual <= previous {
        return Err(Error::NonCanonicalField { previous, actual });
    }
    Ok(())
}
