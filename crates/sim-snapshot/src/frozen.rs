//! A proof-only cache for explicitly audited construction values. Normal
//! State encoding/decoding never depends on this cache.

use crate::{Decoder, Encoder, Error, Kind, OwnerCodec, State};
use std::{
    ops::{Deref, DerefMut},
    sync::{Arc, OnceLock},
};

/// The raw, normal wire payload of a single audited construction field.
#[derive(Clone)]
pub struct FrozenBinding {
    pub id: u16,
    pub kind: Kind,
    pub bytes: Arc<[u8]>,
}

/// Wrap only owning types with no interior-mutable or externally mutable
/// shared fields. The owning module audits the concrete types. Every mutable
/// borrow of the value invalidates its cached canonical payload beforehand.
pub struct FrozenValue<T> {
    value: T,
    payload: OnceLock<Arc<[u8]>>,
}

impl<T> FrozenValue<T> {
    pub fn new(value: T) -> Self {
        Self {
            value,
            payload: OnceLock::new(),
        }
    }
}

impl<T: Clone> Clone for FrozenValue<T> {
    fn clone(&self) -> Self {
        // A fresh owner must bind its own actual value, not inherit a claim.
        Self::new(self.value.clone())
    }
}

impl<T> Deref for FrozenValue<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for FrozenValue<T> {
    fn deref_mut(&mut self) -> &mut T {
        let _ = self.payload.take();
        &mut self.value
    }
}

impl<T: State> FrozenValue<T> {
    pub fn binding(&self, id: u16) -> Result<FrozenBinding, Error> {
        if self.payload.get().is_none() {
            let mut bytes = Vec::new();
            self.value.write(&mut Encoder::new(&mut bytes))?;
            let _ = self.payload.set(bytes.into());
        }
        Ok(FrozenBinding {
            id,
            kind: T::KIND,
            bytes: self
                .payload
                .get()
                .expect("just initialized immutable payload")
                .clone(),
        })
    }
}

impl<T: State> State for FrozenValue<T> {
    const KIND: Kind = T::KIND;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        // In particular, save_state / file output independently writes the
        // actual owner even if a binding was cached for proof.
        self.value.write(out)
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        Ok(Self::new(T::read(input)?))
    }
}

/// The focused proof projection is not a saved file. It contains a byte
/// marker at a known audited field; the separately captured real payload
/// is compared by the case's binding registry.
pub struct FrozenMarkerCodec;

impl<T: State> OwnerCodec<FrozenValue<T>> for FrozenMarkerCodec {
    const KIND: Kind = T::KIND;
    fn write(_: &FrozenValue<T>, output: &mut Encoder<'_>) -> Result<(), Error> {
        output.u8(0);
        Ok(())
    }
    fn read(_: &mut Decoder<'_>) -> Result<FrozenValue<T>, Error> {
        // A proof marker is never an owner reconstruction path.
        Err(Error::InvalidText)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mutation_clone_and_decode_bind_actual_bytes() {
        let mut a = FrozenValue::new(vec![1u64, 2, 3]);
        let first = a.binding(9).unwrap();
        assert!(Arc::ptr_eq(&first.bytes, &a.binding(9).unwrap().bytes));
        let old = first.bytes.to_vec();
        let b = a.clone();
        let before_b = b.binding(9).unwrap();
        assert_eq!(old.as_slice(), before_b.bytes.as_ref());
        assert!(!Arc::ptr_eq(&first.bytes, &before_b.bytes));
        a[1] = 99;
        let changed = a.binding(9).unwrap();
        assert_ne!(old.as_slice(), changed.bytes.as_ref());
        assert_eq!(old.as_slice(), b.binding(9).unwrap().bytes.as_ref());
        let mut canonical = Vec::new();
        a.write(&mut Encoder::new(&mut canonical)).unwrap();
        assert_eq!(canonical.as_slice(), changed.bytes.as_ref());
        let mut decoder = Decoder::new(&canonical);
        let c = FrozenValue::<Vec<u64>>::read(&mut decoder).unwrap();
        decoder.finish().unwrap();
        let actual = c.binding(9).unwrap();
        assert_eq!(actual.bytes.as_ref(), canonical);
        assert!(!Arc::ptr_eq(&changed.bytes, &actual.bytes));
        let marker: Result<FrozenValue<Vec<u64>>, Error> =
            FrozenMarkerCodec::read(&mut Decoder::new(&[0]));
        assert!(matches!(marker, Err(Error::InvalidText)));
    }
}
