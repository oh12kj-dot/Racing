//! Canonical values shared by the owning simulation modules.

use crate::{Decoder, Encoder, Error, Kind, RecordDecoder, RecordEncoder};
use std::{collections::VecDeque, ops::Range, sync::Arc};

/// Wire representation of an owned simulation value.
pub trait State: Sized {
    const KIND: Kind;
    fn write(&self, output: &mut Encoder<'_>) -> Result<(), Error>;
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error>;
}

pub fn write_field<T: State>(
    record: &mut RecordEncoder<'_>,
    id: u16,
    value: &T,
) -> Result<(), Error> {
    record.field(id, T::KIND, |output| value.write(output))
}

pub fn read_field<T: State>(record: &mut RecordDecoder<'_, '_>, expected: u16) -> Result<T, Error> {
    let field = record.next_field()?.ok_or(Error::Truncated)?;
    if field.id != expected {
        return Err(Error::UnexpectedField {
            expected,
            actual: field.id,
        });
    }
    field.decode(T::KIND, T::read)
}

pub fn finish_record(record: &mut RecordDecoder<'_, '_>) -> Result<(), Error> {
    if record.next_field()?.is_some() {
        return Err(Error::TrailingBytes);
    }
    Ok(())
}

macro_rules! scalar {
    ($ty:ty, $kind:ident, $method:ident) => {
        impl State for $ty {
            const KIND: Kind = Kind::$kind;

            fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
                out.$method(*self);
                Ok(())
            }

            fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
                input.$method()
            }
        }
    };
}

scalar!(bool, Bool, flag);
scalar!(f64, Float64, f64);
scalar!(f32, Bytes, f32);
scalar!(i8, Signed, i8);
scalar!(i32, Signed, i32);
scalar!(i64, Signed, i64);
scalar!(u8, Unsigned, u8);
scalar!(u16, Unsigned, u16);
scalar!(u32, Unsigned, u32);
scalar!(u64, Unsigned, u64);

impl State for usize {
    const KIND: Kind = Kind::Unsigned;

    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        out.count(*self)
    }

    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        input.count(usize::MAX)
    }
}

impl State for String {
    const KIND: Kind = Kind::Bytes;

    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        out.count(self.len())?;
        out.bytes(self.as_bytes());
        Ok(())
    }

    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        let length = input.count(input.remaining())?;
        let value = std::str::from_utf8(input.bytes(length)?).map_err(|_| Error::InvalidText)?;
        Ok(value.to_owned())
    }
}

impl<T: State> State for Option<T> {
    const KIND: Kind = Kind::Variant;

    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        out.flag(self.is_some());
        if let Some(value) = self {
            value.write(out)?;
        }
        Ok(())
    }

    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        if input.flag()? {
            Ok(Some(T::read(input)?))
        } else {
            Ok(None)
        }
    }
}

fn write_sequence<'a, T: State + 'a>(
    out: &mut Encoder<'_>,
    values: impl ExactSizeIterator<Item = &'a T>,
) -> Result<(), Error> {
    out.count(values.len())?;
    for value in values {
        value.write(out)?;
    }
    Ok(())
}

fn read_sequence<T: State>(input: &mut Decoder<'_>, limit: usize) -> Result<Vec<T>, Error> {
    // Even a zero-width element may be legal. Keep the initial allocation
    // small, and let validated elements drive any later growth.
    let length = input.count(limit.min(input.remaining()))?;
    let mut result = Vec::with_capacity(length.min(64));
    for _ in 0..length {
        result.push(T::read(input)?);
    }
    Ok(result)
}

impl<T: State> State for Vec<T> {
    const KIND: Kind = Kind::Sequence;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        write_sequence(out, self.iter())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        read_sequence(input, u32::MAX as usize)
    }
}

impl<T: State> State for VecDeque<T> {
    const KIND: Kind = Kind::Sequence;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        write_sequence(out, self.iter())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        read_sequence(input, u32::MAX as usize).map(VecDeque::from)
    }
}

impl<T: State, const N: usize> State for [T; N] {
    const KIND: Kind = Kind::Sequence;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        write_sequence(out, self.iter())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        read_sequence(input, N)?
            .try_into()
            .map_err(|_| Error::LengthOutOfRange)
    }
}

macro_rules! indirect {
    ($owner:ident) => {
        impl<T: State> State for $owner<T> {
            const KIND: Kind = T::KIND;
            fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
                self.as_ref().write(out)
            }
            fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
                T::read(input).map(Self::new)
            }
        }
    };
}

indirect!(Arc);
indirect!(Box);

impl<T: State> State for Range<T> {
    const KIND: Kind = Kind::Record;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        self.start.write(out)?;
        self.end.write(out)
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        Ok(Self {
            start: T::read(input)?,
            end: T::read(input)?,
        })
    }
}

macro_rules! tuple {
    ($($ty:ident $element:tt),+) => {
        impl<$($ty: State),+> State for ($($ty,)+) {
            const KIND: Kind = Kind::Record;
            fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
                $(self.$element.write(out)?;)+
                Ok(())
            }
            fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
                Ok(($($ty::read(input)?,)+))
            }
        }
    };
}

tuple!(A 0, B 1);
tuple!(A 0, B 1, C 2);
tuple!(A 0, B 1, C 2, D 3);
tuple!(A 0, B 1, C 2, D 3, E 4);

/// Declare the explicitly numbered fields of an owned type. Exhaustive
/// destructuring and construction make a newly added field a compiler error.
#[macro_export]
macro_rules! state_record {
    ($ty:ty { $($(#[$attribute:meta])* $id:literal => $field:ident),* $(,)? }; $($skip:ident = $value:expr),* $(,)?) => {
        impl $crate::State for $ty {
            const KIND: $crate::Kind = $crate::Kind::Record;

            fn write(&self, output: &mut $crate::Encoder<'_>) -> Result<(), $crate::Error> {
                let Self { $($(#[$attribute])* $field,)* $($skip: _,)* } = self;
                output.sized(|payload| {
                    let mut record = payload.record();
                    $($(#[$attribute])* $crate::write_field(&mut record, $id, $field)?;)*
                    Ok(())
                })
            }
            fn read(input: &mut $crate::Decoder<'_>) -> Result<Self, $crate::Error> {
                let length = usize::try_from(input.u32()?).map_err(|_| $crate::Error::LengthOutOfRange)?;
                let mut payload = $crate::Decoder::new(input.bytes(length)?);
                let mut record = payload.record();
                let value = Self {
                    $($(#[$attribute])* $field: $crate::read_field(&mut record, $id)?,)*
                    $($skip: $value,)*
                };
                $crate::finish_record(&mut record)?;
                Ok(value)
            }
        }
    };
    ($ty:ty { $($(#[$attribute:meta])* $id:literal => $field:ident),* $(,)? }) => {
        $crate::state_record!($ty { $($(#[$attribute])* $id => $field),* };);
    };
}

impl<T: State + Ord> State for std::collections::BTreeSet<T> {
    const KIND: Kind = Kind::Sequence;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        write_sequence(out, self.iter())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        let values = read_sequence(input, u32::MAX as usize)?;
        if values.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(Error::InvalidText);
        }
        Ok(values.into_iter().collect())
    }
}

impl State for &'static str {
    const KIND: Kind = Kind::Bytes;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        out.count(self.len())?;
        out.bytes(self.as_bytes());
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        let length = input.count(input.remaining())?;
        let value = std::str::from_utf8(input.bytes(length)?).map_err(|_| Error::InvalidText)?;
        let index = crate::labels::LABELS
            .binary_search(&value)
            .map_err(|_| Error::InvalidText)?;
        Ok(crate::labels::LABELS[index])
    }
}

/// An explicit adapter owned by the crate that can construct the target.
/// Live simulation owners do not implement the generic `State` trait.
pub trait OwnerCodec<T> {
    const KIND: Kind;
    fn write(value: &T, output: &mut Encoder<'_>) -> Result<(), Error>;
    fn read(input: &mut Decoder<'_>) -> Result<T, Error>;
}

/// The existing wire representation of a value, not a simulation owner.
pub struct ValueCodec;

impl<T: State> OwnerCodec<T> for ValueCodec {
    const KIND: Kind = T::KIND;
    fn write(value: &T, output: &mut Encoder<'_>) -> Result<(), Error> {
        value.write(output)
    }
    fn read(input: &mut Decoder<'_>) -> Result<T, Error> {
        T::read(input)
    }
}

pub struct OptionalOwner<C>(std::marker::PhantomData<C>);

impl<T, C: OwnerCodec<T>> OwnerCodec<Option<T>> for OptionalOwner<C> {
    const KIND: Kind = Kind::Variant;
    fn write(value: &Option<T>, output: &mut Encoder<'_>) -> Result<(), Error> {
        output.flag(value.is_some());
        if let Some(value) = value {
            C::write(value, output)?;
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Option<T>, Error> {
        if input.flag()? {
            Ok(Some(C::read(input)?))
        } else {
            Ok(None)
        }
    }
}

/// Array of owner records with an explicit upper bound before allocating.
pub struct OwnerSequence<C, const LIMIT: usize>(std::marker::PhantomData<C>);

impl<T, C: OwnerCodec<T>, const LIMIT: usize> OwnerCodec<Vec<T>> for OwnerSequence<C, LIMIT> {
    const KIND: Kind = Kind::Sequence;
    fn write(values: &Vec<T>, output: &mut Encoder<'_>) -> Result<(), Error> {
        if values.len() > LIMIT {
            return Err(Error::LengthOutOfRange);
        }
        output.count(values.len())?;
        for value in values {
            C::write(value, output)?;
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Vec<T>, Error> {
        let count = input.count(LIMIT.min(input.remaining()))?;
        (0..count).map(|_| C::read(input)).collect()
    }
}

#[doc(hidden)]
pub fn write_owner_field<T, C: OwnerCodec<T>>(
    record: &mut RecordEncoder<'_>,
    id: u16,
    value: &T,
) -> Result<(), Error> {
    record.field(id, C::KIND, |output| C::write(value, output))
}

#[doc(hidden)]
pub fn read_owner_field<T, C: OwnerCodec<T>>(
    record: &mut RecordDecoder<'_, '_>,
    expected: u16,
) -> Result<T, Error> {
    let field = record.next_field()?.ok_or(Error::Truncated)?;
    if field.id != expected {
        return Err(Error::UnexpectedField {
            expected,
            actual: field.id,
        });
    }
    field.decode(C::KIND, C::read)
}

#[doc(hidden)]
#[macro_export]
macro_rules! owner_codec_or_value {
    () => {
        $crate::ValueCodec
    };
    ($ty:ty) => {
        $ty
    };
}

/// Define a codec adapter next to the owner. Fields without a custom adapter
/// use the normal value codec. The record lists every field, so new fields
/// cannot silently disappear when constructing a fresh owner.
#[macro_export]
macro_rules! owner_record {
    ($vis:vis $adapter:ident for $owner:ident {
        $($(#[$attribute:meta])* $id:literal => $field:ident $(: $codec:ty)?),* $(,)?
    }; $($skip:ident = $value:expr),* $(,)?) => {
        #[doc(hidden)]
        $vis struct $adapter;

        impl $crate::OwnerCodec<$owner> for $adapter {
            const KIND: $crate::Kind = $crate::Kind::Record;

            fn write(value: &$owner, output: &mut $crate::Encoder<'_>) -> Result<(), $crate::Error> {
                let $owner { $($(#[$attribute])* $field,)* $($skip: _,)* } = value;
                output.sized(|payload| {
                    let mut record = payload.record();
                    $($(#[$attribute])* $crate::write_owner_field::<_, $crate::owner_codec_or_value!($($codec)?)>(&mut record, $id, $field)?;)*
                    Ok(())
                })
            }

            fn read(input: &mut $crate::Decoder<'_>) -> Result<$owner, $crate::Error> {
                let length = usize::try_from(input.u32()?).map_err(|_| $crate::Error::LengthOutOfRange)?;
                let mut payload = $crate::Decoder::new(input.bytes(length)?);
                let mut record = payload.record();
                let value = $owner {
                    $($(#[$attribute])* $field: $crate::read_owner_field::<_, $crate::owner_codec_or_value!($($codec)?)>(&mut record, $id)?,)*
                    $($skip: $value,)*
                };
                $crate::finish_record(&mut record)?;
                Ok(value)
            }
        }
    };
    ($vis:vis $adapter:ident for $owner:ident {
        $($(#[$attribute:meta])* $id:literal => $field:ident $(: $codec:ty)?),* $(,)?
    }) => {
        $crate::owner_record!($vis $adapter for $owner { $($(#[$attribute])* $id => $field $(: $codec)?),* };);
    };
}

/// Select the proof codec only when a field has an explicitly audited override.
#[doc(hidden)]
#[macro_export]
macro_rules! projected_codec {
    () => {
        $crate::ValueCodec
    };
    ($normal:ty) => {
        $normal
    };
    ($normal:ty => $proof:ty) => {
        $proof
    };
}

/// Generate the full and proof-only encoders from the same exhaustive field
/// declaration. A new field without an explicit override is always included
/// in both encodings. Ordinary canonical read/write keeps its existing codec.
#[macro_export]
macro_rules! owner_record_pair {
    ($vis:vis $full:ident, $proof:ident for $owner:ident {
        $($(#[$attribute:meta])* $id:literal => $field:ident
            $(: $codec:ty $(=> $projected:ty)?)?),* $(,)?
    }; $($skip:ident = $value:expr),* $(,)?) => {
        $crate::owner_record!($vis $full for $owner {
            $($(#[$attribute])* $id => $field $(: $codec)?),*
        }; $($skip = $value),*);
        $crate::owner_record!($vis $proof for $owner {
            $($(#[$attribute])* $id => $field : $crate::projected_codec!($($codec $(=> $projected)?)?)),*
        }; $($skip = $value),*);
    };
}
